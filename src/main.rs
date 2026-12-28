mod advanced;
mod platform;
mod profile;
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use profile::Profile;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const DATA: &str = "/data/adb/easytier_mobile";
const MODULE: &str = "/data/adb/modules/easytier_mobile";
const LIMIT: u64 = 90112;
fn path(name: &str) -> PathBuf {
    Path::new(".").join(name)
}
fn core() -> PathBuf {
    env::current_exe().unwrap().with_file_name("easytier-core")
}
fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn random_id() -> Result<String> {
    let mut b = [0; 8];
    fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(format!("{:016x}", u64::from_ne_bytes(b)))
}
fn atomic(file: &str, content: &[u8]) -> Result<()> {
    let tmp = format!("{file}.new");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(content)?;
    f.sync_all()?;
    fs::rename(tmp, file)?;
    Ok(())
}
// Policy routing entries belong to this boot only.
fn rule_file() -> &'static str {
    if platform::android() {
        "/dev/.easytier-mobile-rules.json"
    } else {
        "rules.json"
    }
}
fn config(id: &str) -> String {
    format!("{id}.toml")
}
fn check(p: &Profile) -> Result<()> {
    if p.remote {
        return Ok(());
    }
    let tmp = "validate.toml";
    atomic(tmp, p.toml()?.as_bytes())?;
    let result = Command::new(core())
        .args(["--check-config", "-c", tmp])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = fs::remove_file(tmp);
    ensure!(
        result.context("核心不可执行")?.success(),
        "EasyTier 核心拒绝配置，请检查地址、协议、路由和 MTU"
    );
    Ok(())
}
enum Event {
    Request(UnixStream),
    #[cfg(target_os = "linux")]
    Change,
    Line(String, u32, String),
    End(String, u32),
    #[cfg(target_os = "linux")]
    Quit,
}
#[derive(Default)]
struct State {
    desired: bool,
    power: u8,
    child: Option<Child>,
    devices: BTreeSet<String>,
    peers: BTreeSet<String>,
    last: [u64; 2],
    active: Option<Instant>,
    start: Option<Instant>,
    retry: Option<Instant>,
    failures: u32,
    reason: String,
    events: VecDeque<(u64, String)>,
}
impl State {
    fn note(&mut self, s: &str) {
        if self.events.len() >= 40 {
            self.events.pop_front();
        }
        self.events.push_back((stamp(), s.to_owned()));
    }
    fn state(&mut self, s: &str) {
        if self.reason != s {
            self.reason = s.into();
            self.note(s)
        }
    }
    fn clear(&mut self) {
        self.peers.clear();
        self.devices.clear();
        self.active = None;
        self.start = None;
        self.last = [0, 0];
        self.power = 0;
    }
    fn stop(&mut self, why: &str) {
        if let Some(mut c) = self.child.take() {
            unsafe {
                libc::kill(c.id() as i32, libc::SIGTERM);
            }
            for _ in 0..20 {
                if matches!(c.try_wait(), Ok(Some(_))) {
                    break;
                }
                thread::sleep(Duration::from_millis(50))
            }
            let _ = c.kill();
            let _ = c.wait();
        }
        self.clear();
        self.retry = None;
        self.failures = 0;
        self.state(why)
    }
    fn failure(&mut self) {
        if self.start.is_some_and(|s| s.elapsed().as_secs() >= 300) {
            self.failures = 0
        }
        self.clear();
        self.failures += 1;
        if self.failures >= 6 {
            self.desired = false;
            self.retry = None;
            self.state("连续启动失败，已停止重试");
            return;
        }
        let wait = [5, 15, 30, 60, 120][self.failures as usize - 1];
        self.retry = Some(Instant::now() + Duration::from_secs(wait));
        self.state(&format!("核心退出，{wait} 秒后重试"))
    }
    fn spawn(&mut self, p: &Profile, tx: Sender<Event>) -> Result<()> {
        platform::tun_path()?;
        let mut cmd = Command::new(core());
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env_clear()
            .env(
                "PATH",
                "/system/bin:/system/xbin:/sbin:/vendor/bin:/bin:/usr/bin",
            )
            .env("HOME", env::current_dir()?)
            .env("ET_CONSOLE_LOG_LEVEL", "info")
            .env("NO_COLOR", "1");
        if p.mode == "smart" {
            cmd.stdin(Stdio::piped()).env("ETM_POWER_PIPE", "1");
        }
        // IPv4 loopback listener with exclusively IPv6 ACL, no management clients.
        let port = std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()?
            .port();
        cmd.args([
            "--rpc-portal",
            &format!("127.0.0.1:{port}"),
            "--rpc-portal-whitelist",
            "::1/128",
        ]);
        if p.remote {
            cmd.env("ET_CONFIG_SERVER", &p.server)
                .env("ET_MACHINE_ID", &p.machine)
                .env("ET_HOSTNAME", &p.host);
        } else {
            atomic(&config(&p.id), p.toml()?.as_bytes())?;
            cmd.arg("-c").arg(config(&p.id));
            self.devices.insert(p.device());
        }
        #[cfg(target_os = "linux")]
        unsafe {
            use std::os::unix::process::CommandExt;
            let parent = libc::getpid();
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                    || libc::getppid() != parent
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut c = cmd.spawn().context("启动核心失败")?;
        let id = p.id.clone();
        let pid = c.id();
        let out = c.stdout.take().unwrap();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if [
                    "ETM_POWER ",
                    "tun device",
                    "peer added",
                    "peer removed",
                    "failed to start",
                    "failed to connect to server",
                    "changed ip",
                    "listener add failed",
                ]
                .iter()
                .any(|s| line.contains(s))
                    && tx.send(Event::Line(id.clone(), pid, line)).is_err()
                {
                    return;
                }
            }
            let _ = tx.send(Event::End(id, pid));
        });
        self.child = Some(c);
        self.start = Some(Instant::now());
        self.active = self.start;
        self.retry = None;
        self.state("核心已启动");
        Ok(())
    }
    fn line(&mut self, l: &str) {
        if let Some(stage) = l.strip_prefix("ETM_POWER ") {
            let (power, reason) = match stage {
                "0" => (0, "恢复正常连接策略"),
                "1" => (1, "息屏空闲，减少主动打洞和心跳"),
                "2" => (2, "深度省电，仅清理冗余直连"),
                _ => return,
            };
            self.power = power;
            self.note(reason);
            return;
        }
        let mut clean = String::new();
        let mut esc = false;
        for c in l.chars() {
            if c == '\u{1b}' {
                esc = true
            } else if esc {
                if c == 'm' {
                    esc = false
                }
            } else {
                clean.push(c)
            }
        }
        let l = &clean;
        if l.contains("tun device ready") {
            if let Some(dev) = l
                .split("dev=")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .map(|s| s.trim_matches('"'))
            {
                if platform::safe_device(dev) {
                    self.devices.insert(dev.to_string());
                }
            }
            self.note("虚拟网卡已就绪");
        } else if l.contains("peer added") || l.contains("peer removed") {
            if let Some(id) = l
                .split("peer_id=")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .and_then(|s| s.parse::<u32>().ok())
            {
                if l.contains("peer removed") {
                    self.peers.remove(&id.to_string());
                } else {
                    self.peers.insert(id.to_string());
                }
            }
        } else if l.contains("tun device error") {
            self.note("网卡创建失败，请检查 TUN 和网段")
        } else if l.contains("listener add failed") {
            self.note("监听失败，请检查端口占用")
        } else if l.contains("failed to connect to server") {
            self.note("配置服务器连接失败")
        } else if l.contains("failed to start") {
            self.note("核心实例启动失败")
        }
    }
}

fn pause_for_battery(limit: u8, charging: bool, level: Option<u8>) -> bool {
    limit > 0 && !charging && level.is_some_and(|v| v <= limit)
}

struct Manager {
    list: Vec<Profile>,
    states: BTreeMap<String, State>,
    tx: Sender<Event>,
    rules: BTreeSet<String>,
    wake: bool,
    charging: bool,
    level: Option<u8>,
    wifi: Option<bool>,
    issue: String,
}
impl Manager {
    fn load(tx: Sender<Event>, boot: bool) -> Result<Self> {
        let list: Vec<Profile> = if path("profiles.json").exists() {
            serde_json::from_slice(&fs::read("profiles.json")?)?
        } else {
            vec![]
        };
        let mut states = BTreeMap::new();
        for p in &list {
            ensure!(
                p.id.len() == 16 && p.id.bytes().all(|c| c.is_ascii_hexdigit()),
                "配置标识损坏"
            );
            states.insert(
                p.id.clone(),
                State {
                    desired: boot && p.boot && p.mode != "manual",
                    ..Default::default()
                },
            );
        }
        let rules = fs::read(rule_file())
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        Ok(Self {
            list,
            states,
            tx,
            rules,
            wake: false,
            charging: false,
            level: None,
            wifi: None,
            issue: String::new(),
        })
    }
    fn routes(&mut self) {
        let devs = self
            .states
            .values()
            .flat_map(|s| s.devices.iter().cloned())
            .collect();
        let wanted = platform::prefixes(&devs);
        if wanted == self.rules {
            return;
        }
        for x in self.rules.clone().difference(&wanted) {
            if platform::rule(false, x) {
                self.rules.remove(x);
            } else {
                self.issue = "部分路由未能清理".into()
            }
        }
        for x in wanted.difference(&self.rules.clone()) {
            if platform::rule(true, x) {
                self.rules.insert(x.clone());
            } else {
                self.issue = "系统拒绝路由规则，可能无法访问虚拟网段".into()
            }
        }
        let _ = atomic(rule_file(), json!(self.rules).to_string().as_bytes());
    }
    fn tick(&mut self) {
        self.issue.clear();
        (self.charging, self.level) = platform::battery();
        self.wifi = self
            .list
            .iter()
            .any(|p| p.wifi && self.states[&p.id].desired)
            .then(platform::wifi);
        let mut wake = false;
        if self.level.is_none()
            && self
                .list
                .iter()
                .any(|p| p.battery > 0 && self.states[&p.id].desired)
        {
            self.issue = "无法读取电量，低电量暂停未生效".into();
        }
        // Share a single system query across all eligible profiles per tick.
        let mut screen = None;
        for p in &self.list {
            let s = self.states.get_mut(&p.id).unwrap();
            if !s.desired {
                continue;
            }
            if p.wifi && self.wifi != Some(true) {
                s.stop("等待 Wi-Fi 默认网络");
                continue;
            }
            if pause_for_battery(p.battery, self.charging, self.level) {
                s.stop("电量过低，已暂停");
                continue;
            }
            if s.child.is_none() && s.retry.is_none_or(|t| Instant::now() >= t) {
                if let Err(e) = s.spawn(p, self.tx.clone()) {
                    s.note(&e.to_string());
                    s.failure();
                }
            }
            if s.child.is_none() {
                continue;
            }
            if p.mode == "smart" {
                let bytes = platform::counters(&s.devices);
                let idle = bytes == s.last
                    && !self.charging
                    && !*screen.get_or_insert_with(|| {
                        platform::interactive().unwrap_or_else(|| {
                            self.issue = "无法识别屏幕状态，智能省电保持正常连接".into();
                            true
                        })
                    });
                let sample = if idle { platform::elapsed() } else { 0 };
                s.last = bytes;
                if let Some(pipe) = s.child.as_mut().and_then(|c| c.stdin.as_mut()) {
                    if writeln!(pipe, "{sample}").is_err() {
                        self.issue = "无法更新核心省电策略".into();
                    }
                }
            }
            if p.mode == "manual" {
                let bytes = platform::counters(&s.devices);
                if bytes != s.last {
                    s.active = Some(Instant::now());
                    s.last = bytes
                }
                if s.active
                    .is_some_and(|t| t.elapsed().as_secs() >= u64::from(p.idle) * 60)
                {
                    s.desired = false;
                    s.stop("空闲超时，已断开");
                    continue;
                }
            }
            wake |= p.mode == "charge" && self.charging;
        }
        if wake {
            self.wake = platform::wake(true);
            if !self.wake {
                self.issue = "系统不支持限时唤醒，仍允许休眠".into()
            }
        } else if self.wake {
            platform::wake(false);
            self.wake = false;
        }
        self.routes()
    }
    fn view(&self) -> Value {
        let ips = platform::interfaces();
        let rows=self.list.iter().map(|p|{
 let s=&self.states[&p.id];let addresses=s.devices.iter().filter_map(|d|ips.get(d)).collect::<Vec<_>>();
 json!({"power":s.power,"profile":p.public(),"running":s.child.is_some(),"desired":s.desired,"status":s.reason,"ips":addresses,"bytes":platform::counters(&s.devices),"peers":s.peers,"events":s.events,"seconds":s.start.map(|t|t.elapsed().as_secs())})
 }).collect::<Vec<_>>();
        json!({"rows":rows,"charging":self.charging,"battery":self.level,"wifi":self.wifi,"wake":self.wake,"issue":self.issue})
    }
    fn handle(&mut self, v: Value) -> Result<Value> {
        let op = v["op"].as_str().unwrap_or("");
        let id = v["id"].as_str().unwrap_or("");
        let pos = self.list.iter().position(|p| p.id == id);
        match op {
            "list" => return Ok(self.view()),
            "import" => {
                let p = advanced::import(v["text"].as_str().context("请粘贴配置")?)?;
                return Ok(json!({"draft":p}));
            }
            "export" | "wireguard" => {
                ensure!(v["confirmed"] == true, "请确认导出含密钥的文件");
                let p = &self.list[pos.context("未找到配置")?];
                ensure!(!p.remote, "远程下发的网络由服务端管理");
                let output = if op == "export" {
                    p.render(true)?
                } else {
                    p.advanced.portal.conf(
                        v["client"].as_str().unwrap_or(""),
                        v["endpoint"].as_str().unwrap_or(""),
                        v["routes"].as_str().unwrap_or(""),
                    )?
                };
                return Ok(json!({"text":output}));
            }
            "save" => {
                let mut raw = v["profile"].clone();
                if let Some(o) = raw.as_object_mut() {
                    if id.is_empty() {
                        o.entry("mode").or_insert(json!("smart"));
                        o.entry("idle").or_insert(json!(30));
                        if o["mode"] == "smart" {
                            o.entry("battery").or_insert(json!(15));
                        }
                    }
                    o.remove("hasServer");
                    o.remove("hasSecret");
                }
                let mut p: Profile = serde_json::from_value(raw).context("配置字段类型错误")?;
                ensure!(p.id == id, "配置 ID 无效");
                if p.id.is_empty() {
                    ensure!(self.list.len() < 24, "最多保存 24 份配置");
                    p.id = random_id()?
                } else {
                    ensure!(pos.is_some(), "配置已删除")
                }
                p.normalize(pos.map(|i| &self.list[i]))?;
                for q in self.list.iter().filter(|q| q.id != id) {
                    ensure!(p.name != q.name, "配置名称重复");
                    p.compatible(q)?;
                }
                check(&p)?;
                let mut next = self.list.clone();
                if let Some(i) = pos {
                    next[i] = p.clone()
                } else {
                    next.push(p.clone())
                }
                atomic("profiles.json", &serde_json::to_vec(&next)?)?;
                self.list = next;
                let s = self.states.entry(p.id.clone()).or_default();
                if s.desired {
                    s.stop("配置更新，正在重启")
                }
                let _ = fs::remove_file(config(&p.id));
            }
            "delete" => {
                let i = pos.context("未找到配置")?;
                ensure!(!self.states[id].desired, "请先断开网络");
                let mut next = self.list.clone();
                next.remove(i);
                atomic("profiles.json", &serde_json::to_vec(&next)?)?;
                self.list = next;
                self.states.remove(id);
                let _ = fs::remove_file(config(id));
            }
            "start" | "stop" | "restart" => {
                let s = self.states.get_mut(id).context("未找到配置")?;
                if op != "start" {
                    s.stop("已断开")
                }
                s.desired = op != "stop"
            }
            "stop-all" => {
                for s in self.states.values_mut() {
                    s.desired = false;
                    s.stop("已断开")
                }
            }
            _ => bail!("不支持的操作"),
        }
        self.tick();
        Ok(self.view())
    }
}

fn request(io: &mut UnixStream) -> Result<Value> {
    io.set_read_timeout(Some(Duration::from_secs(3)))?;
    let mut buf = vec![];
    io.take(LIMIT + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() as u64 <= LIMIT, "请求过大");
    Ok(serde_json::from_slice(&buf)?)
}
fn serve(boot: bool) -> Result<()> {
    use std::os::fd::AsRawFd;
    let lock = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open("manager.lock")?;
    ensure!(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0,
        "管理器已运行"
    );
    let _ = fs::remove_file("manager.sock");
    let sock = UnixListener::bind("manager.sock")?;
    let (tx, rx) = mpsc::channel();
    let mut m = Manager::load(tx.clone(), boot)?;
    let sender = tx.clone();
    thread::spawn(move || {
        for io in sock.incoming().flatten() {
            if sender.send(Event::Request(io)).is_err() {
                break;
            }
        }
    });
    let sender = tx.clone();
    thread::spawn(move || platform::watch(sender));
    #[cfg(target_os = "linux")]
    {
        let sender = tx.clone();
        thread::spawn(move || unsafe {
            let fd = libc::inotify_init1(libc::IN_CLOEXEC);
            if fd < 0 {
                return;
            }
            let d = std::ffi::CString::new(MODULE).unwrap();
            if libc::inotify_add_watch(
                fd,
                d.as_ptr(),
                libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF,
            ) >= 0
            {
                let mut events = [0u8; 4096];
                while libc::read(fd, events.as_mut_ptr().cast(), events.len()) > 0 {
                    if disabled() {
                        let _ = sender.send(Event::Quit);
                        break;
                    }
                }
            }
            libc::close(fd);
        });
    }
    let mut next = Instant::now();
    let mut dirty = None::<Instant>;
    loop {
        if disabled() {
            break;
        }
        let now = Instant::now();
        let retry = m.states.values().filter_map(|s| s.retry).min();
        if next <= now || retry.is_some_and(|t| t <= now) || dirty.is_some_and(|t| t <= now) {
            m.tick();
            dirty = None;
            next = Instant::now() + Duration::from_secs(60);
        }
        let timer = [
            m.states.values().filter_map(|s| s.retry).min(),
            dirty,
            m.states.values().any(|s| s.desired).then_some(next),
        ]
        .into_iter()
        .flatten()
        .min();
        let ev = if let Some(time) = timer {
            match rx.recv_timeout(time.saturating_duration_since(Instant::now())) {
                Ok(e) => e,
                Err(_) => continue,
            }
        } else {
            rx.recv()?
        };
        match ev {
            #[cfg(target_os = "linux")]
            Event::Quit => break,
            #[cfg(target_os = "linux")]
            Event::Change => {
                if m.states.values().any(|s| s.desired) {
                    dirty.get_or_insert_with(|| Instant::now() + Duration::from_millis(750));
                }
            }
            Event::Request(mut io) => {
                let _ = io.set_write_timeout(Some(Duration::from_secs(4)));
                let mut quit = false;
                let result = request(&mut io).and_then(|v| {
                    if v["op"] == "shutdown" {
                        quit = true;
                        Ok(json!({}))
                    } else {
                        m.handle(v)
                    }
                });
                let output = match result {
                    Ok(v) => v,
                    Err(e) => json!({"error":e.to_string()}),
                };
                let _ = serde_json::to_writer(&mut io, &output);
                if quit {
                    break;
                }
            }
            Event::Line(id, pid, l) => {
                if let Some(s) = m
                    .states
                    .get_mut(&id)
                    .filter(|s| s.child.as_ref().is_some_and(|p| p.id() == pid))
                {
                    s.line(&l);
                    if l.contains("tun device ready") {
                        dirty = Some(Instant::now() + Duration::from_secs(1))
                    }
                }
            }
            Event::End(id, pid) => {
                if let Some(s) = m
                    .states
                    .get_mut(&id)
                    .filter(|s| s.child.as_ref().is_some_and(|p| p.id() == pid))
                {
                    if let Some(mut c) = s.child.take() {
                        let _ = c.kill();
                        if let Ok(status) = c.wait() {
                            s.note(&format!("核心退出 {status}"));
                        }
                    }
                    s.failure();
                    next = Instant::now()
                }
            }
        }
    }
    for s in m.states.values_mut() {
        s.stop("已停止")
    }
    m.routes();
    if m.wake {
        platform::wake(false);
    }
    let _ = fs::remove_file("manager.sock");
    Ok(())
}
fn disabled() -> bool {
    platform::android()
        && (!Path::new(MODULE).exists()
            || ["disable", "remove"]
                .iter()
                .any(|f| Path::new(MODULE).join(f).exists()))
}
fn call(body: &[u8]) -> Result<()> {
    let mut sock = UnixStream::connect("manager.sock")
        .context("管理器未运行，请检查模块启用状态并重启手机")?;
    sock.set_read_timeout(Some(Duration::from_secs(30)))?;
    sock.write_all(body)?;
    sock.shutdown(std::net::Shutdown::Write)?;
    let mut r = Vec::new();
    sock.read_to_end(&mut r)?;
    ensure!(!r.is_empty(), "管理器无响应");
    std::io::stdout().write_all(&r)?;
    Ok(())
}
fn run() -> Result<()> {
    unsafe {
        libc::umask(0o077);
    }
    if platform::android() {
        ensure!(unsafe { libc::geteuid() } == 0, "需要模块管理器授权");
        fs::create_dir_all(DATA)?;
        fs::set_permissions(DATA, fs::Permissions::from_mode(0o700))?;
        env::set_current_dir(DATA)?;
    }
    match env::args().nth(1).as_deref() {
        Some("serve") => serve(env::args().nth(2).as_deref() == Some("--boot")),
        Some("shutdown") => call(br#"{"op":"shutdown"}"#),
        Some("list") => call(br#"{"op":"list"}"#),
        Some("call") => {
            let s = env::args().nth(2).context("缺少请求")?;
            ensure!(s.len() < 122000, "请求过大");
            call(&STANDARD.decode(s)?)
        }
        _ => bail!("unknown operation"),
    }
}
fn main() {
    if let Err(e) = run() {
        println!("{}", json!({"error":e.to_string()}));
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_structured_events() {
        let mut s = State::default();
        s.line("new peer added peer_id=987 address=redacted");
        assert!(s.peers.contains("987"));
        s.line("peer removed peer_id=987");
        assert!(s.peers.is_empty());
        s.line("tun device ready dev=\"tun1\"");
        s.line("tun device ready dev=\"../tmp\"");
        assert_eq!(s.devices.len(), 1);
        assert!(s.devices.contains("tun1"));
        assert!(s.events.iter().all(|(_, l)| !l.contains("address=")));
    }
    #[test]
    fn mobile_policy() {
        let mut s = State::default();
        s.line("ETM_POWER 1");
        assert_eq!(s.power, 1);
        s.line("ETM_POWER 2");
        s.line("example ETM_POWER 0");
        assert_eq!(s.power, 2);
        s.line("ETM_POWER 0");
        assert_eq!(s.power, 0);
        s.line("ETM_POWER 1");
        s.clear();
        assert_eq!(s.power, 0);
        assert!(pause_for_battery(15, false, Some(15)));
        assert!(!pause_for_battery(15, false, Some(16)));
        assert!(!pause_for_battery(15, true, Some(10)));
        assert!(!pause_for_battery(0, false, Some(0)));
        assert!(!pause_for_battery(15, false, None));
    }
    #[test]
    fn backoff_ends() {
        let mut s = State {
            desired: true,
            ..Default::default()
        };
        for _ in 0..5 {
            s.failure();
            assert!(s.retry.is_some());
            assert!(s.desired)
        }
        s.failure();
        assert!(!s.desired);
        assert!(s.retry.is_none());
    }
}
