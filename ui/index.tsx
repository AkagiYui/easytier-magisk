import { advanced, Options, Text, Toggle, Transfer } from "./advanced";
import { render } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { version } from "../package.json";
import "./style.css";

function blank() {
  return {
    id: "",
    advanced: advanced(),
    name: "",
    host: "android",
    remote: false,
    server: "",
    machine: "",
    network: "",
    secret: "",
    ip: "",
    peers: "",
    listeners: "",
    subnets: "",
    routes: "",
    exits: "",
    socks: 0,
    mtu: 1380,
    protocol: "udp",
    threads: 1,
    ipv6: true,
    private: false,
    latency: false,
    lazy: true,
    tcp: true,
    udp: true,
    symmetric: false,
    p2p: true,
    upnp: false,
    mode: "smart",
    idle: 30,
    boot: false,
    wifi: false,
    battery: 15,
    hasSecret: false,
    hasServer: false,
  };
}
type Profile = ReturnType<typeof blank>;
type Row = {
  profile: Profile;
  running: boolean;
  power: number;
  desired: boolean;
  ips: string[];
  peers: string[];
  seconds: number | null;
  bytes: number[];
  events: [number, string][];
  status: string;
};
type View = {
  rows: Row[];
  battery: number | null;
  charging: boolean;
  wake: boolean;
  wifi: boolean | null;
  issue: string;
  error?: string;
};
const modeNames: Record<string, string> = {
  smart: "智能省电",
  manual: "按需连接",
  daily: "日常在线",
  charge: "充电常在线",
};
const win = window as any;
let seq = 0;
function request<T = View>(body: unknown): Promise<T> {
  return new Promise((resolve, reject) => {
    if (!win.ksu?.exec)
      return reject(Error("请在支持 KernelSU WebUI 的管理器中打开此模块。"));
    const bytes = new TextEncoder().encode(JSON.stringify(body));
    if (bytes.length > 90112)
      return reject(Error("配置超过 88 KiB，请精简后重试"));
    let data = "";
    for (let i = 0; i < bytes.length; i += 4096)
      data += String.fromCharCode(...bytes.subarray(i, i + 4096));
    const payload = btoa(data);
    const name = "etResult" + ++seq;
    const timeout = setTimeout(() => {
      delete win[name];
      reject(Error("操作超时，请刷新确认状态"));
    }, 35000);
    win[name] = (code: number, out: string) => {
      clearTimeout(timeout);
      delete win[name];
      try {
        const v = JSON.parse(out);
        if (code || v.error) reject(Error(v.error || "操作失败"));
        else resolve(v);
      } catch {
        reject(Error("无法读取管理器响应，请检查授权及安装状态"));
      }
    };
    win.ksu.exec(
      "/data/adb/modules/easytier_mobile/bin/easytier-manager call " + payload,
      "{}",
      name,
    );
  });
}
const paths = [
  "M3 4h7v9H3zM14 4h7v5h-7zM3 17h7v3H3zM14 13h7v7h-7z",
  "M5 14l9-9M5 14h14l-8 6M7 14a2 2 0 1 1-4 0 2 2 0 0 1 4 0M16 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0M21 14a2 2 0 1 1-4 0 2 2 0 0 1 4 0M13 20a2 2 0 1 1-4 0 2 2 0 0 1 4 0",
  "M4 5h4v4H4zM12 7h8M4 15h4v4H4zM12 17h8",
  "M20 3C14 7 3 3 4 14c1 10 20 9 16-11ZM3 21l11-10",
  "M20 11a8 8 0 1 0-2 6M20 4v7h-7",
  "M19 12H5m7-7-7 7 7 7",
  "M4 5h16v14H4zM8 9h3v3H8zM15 9h2m-2 3h2M8 16h9",
  "M12 3l8 3v6q0 6-8 9-8-3-8-9V6zM9 12l2 2 4-5",
  "M3 17l5-10 5 10 5-10 3 6",
  "M4 8h15l-4-4M20 16H5l4 4",
  "M6 6h12v12H6zM9 3v3m6-3v3M9 18v3m6-3v3M3 9h3m-3 6h3m12-6h3m-3 6h3M10 10h4v4h-4z",
  "M9 4h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 9v4M6 16v-3h12v3",
  "M3 5h10v5H3zM11 14h10v5H11zM6 10v6h5m7-2V8h-5",
  "M4 12h16M7 9l-3 3 3 3M17 9l3 3-3 3M12 4v16",
  "M3 12a9 9 0 1 0 18 0 9 9 0 0 0-18 0M3 12h18M12 3q-8 9 0 18 8-9 0-18",
  "M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3M12 14v3",
  "M13 4H4v16h9M10 12h11m-4-4 4 4-4 4",
  "M6 3h8l5 5v13H6zM14 3v6h5M10 13h5m-5 4h4",
];
function Icon({ i }: { i: number }) {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d={paths[i]} />
    </svg>
  );
}
function bytes(n: number) {
  let i = 0;
  while (n >= 1024 && i < 3) {
    i++;
    n /= 1024;
  }
  return n.toFixed(i ? 1 : 0) + " " + ["B", "KB", "MB", "GB"][i];
}
function duration(n: number) {
  return Math.floor(n / 3600) + "时 " + Math.floor((n % 3600) / 60) + "分";
}
function Editor({
  row,
  rows,
  busy,
  save,
  close,
}: {
  row: Row | null;
  rows: Row[];
  busy: boolean;
  save: (p: Profile) => void;
  close: () => void;
}) {
  const [p, set] = useState(row?.profile || blank());
  const [fixed, fix] = useState(!!p.ip);
  const [ask, confirmExit] = useState(false);
  const [changed, dirty] = useState(false);
  const change = (patch: Partial<Profile>) => {
    dirty(true);
    set((prev) => ({ ...prev, ...patch }));
  };
  type K = keyof Profile;
  function field(k: K, title: string, placeholder = "", type = "text") {
    const props = {
      value: String(p[k]),
      placeholder,
      autoComplete: "off",
      spellcheck: false,
      onInput: (e: Event) => {
        const s = (e.target as HTMLInputElement).value;
        change({ [k]: type === "number" ? Number(s) : s });
      },
    };
    return (
      <label class="field">
        {title}
        {type === "multi" ? (
          <textarea rows={3} {...props} />
        ) : (
          <input type={type} {...props} />
        )}
      </label>
    );
  }
  function select(k: K, name: string, opts: (number | string)[], suffix = "") {
    return (
      <label class="row">
        {name}
        <select
          value={String(p[k])}
          onChange={(e) =>
            change({
              [k]:
                typeof p[k] === "number"
                  ? Number(e.currentTarget.value)
                  : e.currentTarget.value,
            })
          }
        >
          {opts.map((o) => (
            <option value={o}>{o === 0 ? "关闭" : o + suffix}</option>
          ))}
        </select>
      </label>
    );
  }
  function toggle(k: K, name: string, hint = "") {
    return (
      <label class="row">
        <span>
          {name}
          {hint && <small>{hint}</small>}
        </span>
        <input
          type="checkbox"
          checked={!!p[k]}
          onChange={(e) => change({ [k]: e.currentTarget.checked })}
        />
      </label>
    );
  }
  function suggest() {
    const used = new Set(
      rows
        .filter((r) => r.profile.id !== p.id)
        .flatMap((r) => [
          r.profile.socks,
          ...r.profile.advanced.forwards.map((x) =>
            Number(x.bind_addr.split(":").pop()),
          ),
          Number(r.profile.advanced.portal.wireguard_listen.split(":").pop()),
          ...[...r.profile.listeners.matchAll(/:(\d+)/g)].map((m) =>
            Number(m[1]),
          ),
        ]),
    );
    let port = 11010;
    while (used.has(port)) port++;
    change({ listeners: "udp://0.0.0.0:" + port + "\ntcp://0.0.0.0:" + port });
  }
  const [tab, go] = useState("");
  const [text, input] = useState(""),
    [error, warn] = useState(""),
    [down, download] = useState(false),
    [loading, wait] = useState(false);
  const top = useRef(0);
  const a = p.advanced,
    f = a.flags;
  const update = (advanced: typeof a) => change({ advanced });
  const setA = (v: Partial<typeof a>) => update({ ...a, ...v });
  const setF = (v: Partial<typeof f>) => setA({ flags: { ...f, ...v } });
  const count = (s: string) => (s.trim() ? s.trim().split(/\s+/).length : 0);
  const derps = p.peers
    .split("\n")
    .filter((x) => x.trim().startsWith("derp://")).length;
  const pages: Record<string, [string, string, number]> = {
    basic: ["基础配置", p.remote ? "远程下发" : p.ip || "自动分配 IPv4", 6],
    nodes: [
      "节点与监听",
      count(p.peers) + " 个节点 · " + count(p.listeners) + " 个监听",
      1,
    ],
    derp: [
      "DERP 与安全模式",
      a.secure ? "已开启 · " + derps + " 个节点" : "未开启",
      7,
    ],
    protocol: [
      "协议与打洞",
      p.protocol.toUpperCase() +
        " · " +
        (!p.p2p
          ? "禁用直连"
          : f.p2p_only
            ? "仅直连"
            : p.lazy
              ? "按需直连"
              : "自动直连"),
      8,
    ],
    transport: [
      "传输与纠错",
      [
        f.enable_kcp_proxy ? "KCP" : f.enable_quic_proxy ? "QUIC" : "",
        f.enable_udp_fec || f.enable_udp_fec_kcp || f.enable_udp_fec_quic
          ? "FEC"
          : "",
        f.data_compress_algo === "None" ? "" : f.data_compress_algo,
      ]
        .filter(Boolean)
        .join(" · ") || "默认",
      9,
    ],
    nic: ["网卡与性能", "MTU " + p.mtu + " · " + p.threads + " 线程", 10],
    routes: [
      "子网与路由",
      count(p.subnets) + " 个共享 · " + (a.manual ? "手动" : "自动") + "路由",
      11,
    ],
    forwards: [
      "代理与端口转发",
      (p.socks ? "SOCKS5 · " : "") + a.forwards.length + " 条规则",
      12,
    ],
    relay: [
      "中转策略",
      f.disable_relay_data
        ? "禁止数据中转"
        : f.relay_network_whitelist
          ? "自定义"
          : "不跨网中转",
      13,
    ],
    dns: [
      "Magic DNS",
      (f.accept_dns ? "已启用" : "未启用") +
        " · " +
        a.dns.zone.length +
        " 个区域",
      14,
    ],
    acl: [
      "访问控制 ACL",
      a.acl.chains.length + " 条链 · " + a.acl.group.declares.length + " 个组",
      7,
    ],
    portal: [
      "WireGuard 门户",
      a.portal.enabled ? a.portal.clients.length + " 个客户端" : "未启用",
      15,
    ],
    exits: [
      "出口节点",
      f.enable_exit_node ? "提供出口" : count(p.exits) + " 个出口",
      16,
    ],
    power: [
      "省电策略",
      modeNames[p.mode] + (p.mode === "manual" ? " · " + p.idle + " 分钟" : ""),
      3,
    ],
    file: ["TOML 配置", row ? "导出" : "从文件或文本导入", 17],
  };
  function open(page: string) {
    top.current = scrollY;
    go(page);
    warn("");
    input("");
    scrollTo(0, 0);
  }
  function back() {
    if (tab) {
      go("");
      warn("");
      input("");
      requestAnimationFrame(() => scrollTo(0, top.current));
    } else if (changed) confirmExit(true);
    else close();
  }
  function group(title: string, ids: string[]) {
    return (
      <>
        <h2 class="caption">{title}</h2>
        <article class="menu">
          {ids.map((id) => (
            <button key={id} class="jump" onClick={() => open(id)}>
              <span class={"mark " + (id === "power" ? "eco" : "")}>
                <Icon i={pages[id][2]} />
              </span>
              <span>{pages[id][0]}</span>
              <small>{pages[id][1]}</small>
              <span class="arrow">›</span>
            </button>
          ))}
        </article>
      </>
    );
  }
  async function file(file?: File) {
    if (!file) return;
    if (file.size > (tab === "derp" ? 1048576 : 65536)) {
      warn("文件过大");
      return;
    }
    try {
      input(await file.text());
      warn("");
    } catch {
      warn("文件读取失败，请粘贴文本");
    }
  }
  async function load() {
    wait(true);
    warn("");
    try {
      if (tab === "file") {
        const { draft } = await request<{ draft: Profile }>({
          op: "import",
          text,
        });
        change({
          ...draft,
          hasSecret: false,
          hasServer: false,
          mode: p.mode,
          boot: p.boot,
          idle: p.idle,
          battery: p.battery,
          wifi: p.wifi,
        });
        fix(!!draft.ip);
        top.current = 0;
        back();
      } else {
        const parsed = JSON.parse(text);
        const regions = Object.entries(parsed.Regions || {});
        if (!regions.length || regions.length > 256)
          throw Error("无效的 DERP Map 区域");
        const peers = new Map<string, string>();
        function insert(s: string) {
          peers.set(
            s.toLowerCase().startsWith("derp://")
              ? s.toLowerCase().replace(/\/$/, "").replace(/:443$/, "")
              : s,
            s,
          );
        }
        p.peers
          .split("\n")
          .map((i) => i.trim())
          .filter(Boolean)
          .forEach(insert);
        for (const [id, region] of regions as [string, any][]) {
          if (
            +id <= 0 ||
            region.RegionID !== +id ||
            !Array.isArray(region.Nodes) ||
            region.Nodes.length > 32
          )
            throw Error("区域编号或节点数错误");
          for (const n of region.Nodes) {
            if (n.STUNOnly) continue;
            const port = n.DERPPort || 443;
            if (
              !n.HostName ||
              !n.HostName.split(".").every((s: string) =>
                /^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/i.test(s),
              ) ||
              n.InsecureForTests ||
              n.RegionID !== +id ||
              !Number.isInteger(port) ||
              port < 1 ||
              port > 65535
            )
              throw Error("DERP Map 含无效节点");
            insert("derp://" + n.HostName.toLowerCase() + ":" + port);
          }
        }
        if (
          peers.size > 128 ||
          ![...peers.values()].some((p) => p.startsWith("derp://"))
        )
          throw Error("未发现可用节点或总数超过 128 个");
        change({
          peers: [...peers.values()].join("\n"),
          advanced: { ...a, secure: true },
        });
        input("");
        warn("已合并节点并开启安全模式，可在「节点与监听」中修改。");
      }
    } catch (e) {
      warn(e instanceof SyntaxError ? "JSON 格式错误" : (e as Error).message);
    } finally {
      wait(false);
    }
  }
  const importing = (
    <article>
      <label class="picker">
        选择本地文件
        <input
          type="file"
          onChange={(e) => {
            file(e.currentTarget.files?.[0]);
            e.currentTarget.value = "";
          }}
        />
      </label>
      <Text
        name={tab === "file" ? "或粘贴 TOML" : "或粘贴 DERP Map JSON"}
        value={text}
        on={input}
        kind="multi"
        rows={6}
        hint={tab === "file" ? "[network_identity] …" : '{"Regions": …}'}
      />
      <button class="add" disabled={!text.trim() || loading} onClick={load}>
        {tab === "file" ? "导入到草稿" : "合并到初始节点"}
      </button>
    </article>
  );
  return (
    <>
      <div class="bar editorTitle">
        <button
          class="icon"
          aria-label="返回"
          disabled={busy || loading}
          onClick={back}
        >
          <Icon i={5} />
        </button>
        <h1>{tab ? pages[tab][0] : row ? "编辑网络" : "新建网络"}</h1>
        {tab && <small>{p.name || "新建网络"}</small>}
      </div>
      {ask && (
        <div class="modal">
          <article>
            <h2>放弃未保存的修改？</h2>
            <div class="actions">
              <button onClick={() => confirmExit(false)}>继续编辑</button>
              <button class="red" onClick={close}>
                放弃修改
              </button>
            </div>
          </article>
        </div>
      )}
      {down && (
        <Transfer
          name={p.name + ".toml"}
          run={() =>
            request<{ text: string }>({
              op: "export",
              id: p.id,
              confirmed: true,
            })
          }
          close={() => download(false)}
        />
      )}
      {error && <p class="warning">{error}</p>}
      <fieldset disabled={busy || loading} key={tab}>
        {!tab && (
          <>
            {!row && (
              <div class="seg">
                {["本地配置", "远程下发"].map((s, i) => (
                  <button
                    class={p.remote === !!i ? "chosen" : ""}
                    onClick={() => change({ remote: !!i })}
                  >
                    {s}
                  </button>
                ))}
              </div>
            )}
            <button class="idCard" onClick={() => open("basic")}>
              <span class="mark">
                <Icon i={1} />
              </span>
              <span>
                <b>{p.name || "填写网络信息"}</b>
                <small>
                  {[
                    p.remote ? "远程下发" : p.network || "本地配置",
                    p.host,
                  ].join(" · ")}
                </small>
              </span>
              <span class="arrow">›</span>
            </button>
            {p.remote ? (
              <>
                {group("设备与连接", ["basic", "power"])}
                <p>
                  服务端下发的网络由服务器管理，本机仅控制设备身份和省电策略。
                </p>
              </>
            ) : (
              <>
                {group("连接", ["basic", "nodes", "derp", "power"])}
                {group("传输与路由", [
                  "protocol",
                  "transport",
                  "nic",
                  "routes",
                  "forwards",
                  "relay",
                ])}
                {group("网络服务", ["dns", "acl", "portal", "exits"])}
                {group("配置文件", ["file"])}
              </>
            )}
          </>
        )}
        {tab === "basic" && (
          <article>
            {field("name", "配置名称", "例如 家庭网络")}
            {field("host", "设备名称", "android")}
            {p.remote ? (
              <>
                {field(
                  "server",
                  "配置服务器地址",
                  p.hasServer
                    ? "已保存，留空保留原地址"
                    : "udp://server.example:22020/…",
                  "password",
                )}
                {field("machine", "设备标识", "留空自动生成并保留")}
                <p>
                  填入 -w
                  后的完整地址，包含最后的注册令牌。仅连接你信任的服务器。网段、节点、路由与打洞由服务端下发。
                </p>
              </>
            ) : (
              <>
                {field("network", "网络名称", "同一网络的设备保持一致")}
                {field(
                  "secret",
                  "网络密钥",
                  p.hasSecret ? "已保存，留空保留原密钥" : "输入网络密钥",
                  "password",
                )}
                <label class="row">
                  自动分配虚拟 IPv4
                  <input
                    type="checkbox"
                    checked={!fixed}
                    onChange={() => {
                      if (fixed) change({ ip: "" });
                      fix(!fixed);
                    }}
                  />
                </label>
                {fixed && field("ip", "虚拟 IPv4 与前缀", "10.42.0.2/24")}
              </>
            )}

            {!p.remote && (
              <Toggle
                name="自动分配虚拟 IPv6"
                hint="与 IPv4 同时使用"
                value={a.dhcpv6}
                on={(dhcpv6) =>
                  change({ advanced: { ...a, dhcpv6 }, ipv6: dhcpv6 || p.ipv6 })
                }
              />
            )}
          </article>
        )}
        {tab === "nodes" && (
          <>
            <article>
              {field(
                "peers",
                "初始节点 · 每行一个",
                "udp://node.example:11010",
                "multi",
              )}
              {field(
                "listeners",
                "本机监听 · 可留空",
                "留空时不配置固定监听端口",
                "multi",
              )}
              <button class="minor" onClick={suggest}>
                填入未被其他配置占用的端口
              </button>
              <p>
                至少填写一个初始节点或监听地址。其他应用实际占用情况以启动结果为准。
              </p>
            </article>
            <article>
              <Text
                name="外部监听地址映射"
                hint="udp://node.example:11010"
                kind="multi"
                value={a.mapped}
                on={(mapped) => setA({ mapped })}
              />
              <p>每行一个已映射的地址。此处不会修改路由器。</p>
            </article>
          </>
        )}
        {tab === "derp" && (
          <>
            <article>
              <Toggle
                name="安全模式"
                value={a.secure}
                on={(secure) => setA({ secure })}
                hint="使用 DERP 时必须开启。"
              />
              <p>
                网络名称需 3–64 个字符，密钥至少 16
                字节且含两类字符。可直接在节点列表填写 derp://域名:443。
              </p>
            </article>
            <h2>导入 DERP Map</h2>
            {importing}
            <p>
              已配置 {derps} 个 DERP 节点。支持 1 MiB 以内的 JSON 文件，跳过仅
              STUN 节点。
            </p>
          </>
        )}
        {tab === "power" && (
          <>
            <article>
              {Object.entries(modeNames).map(([key, name], i) => (
                <label class="row">
                  <span>
                    {name}
                    <small>
                      {
                        [
                          "息屏空闲 5 分钟后减少打洞和心跳，15 分钟后清理冗余直连。亮屏、充电或传输数据时恢复。",
                          "手动开启，虚拟网卡空闲后自动断开。",
                          "保留进程并允许休眠，锁屏时可能暂时不可达。",
                          "仅在充电且运行时申请限时唤醒锁。",
                        ][i]
                      }
                    </small>
                  </span>
                  <input
                    type="radio"
                    name="mode"
                    checked={p.mode === key}
                    onChange={() =>
                      change({
                        mode: key,
                        boot: key === "manual" ? false : p.boot,
                      })
                    }
                  />
                </label>
              ))}
              {p.mode === "smart" && (
                <p>
                  允许系统休眠。低电量暂停会断开此网络，充电或电量回升后自动重连。需要持续可用时可关闭低电量暂停。
                </p>
              )}
              {p.mode === "manual"
                ? select(
                    "idle",
                    "空闲断开",
                    [5, 10, 15, 30, 60, 120, 240],
                    " 分钟",
                  )
                : toggle("boot", "开机自动连接")}
              {toggle(
                "wifi",
                "仅 Wi-Fi 时运行",
                "无法识别默认网络时暂停，切换可能有延迟。",
              )}
              {select(
                "battery",
                "低电量暂停",
                [0, 10, 15, 20, 25, 30, 40, 50],
                "%",
              )}
            </article>
          </>
        )}
        {tab === "protocol" && (
          <>
            <article>
              {select("protocol", "首选协议", [
                "udp",
                "tcp",
                "wg",
                "ws",
                "wss",
                "quic",
              ])}
              <Toggle
                name="允许 P2P 直连"
                value={p.p2p}
                on={(p2p) =>
                  change({
                    p2p,
                    lazy: p2p && p.lazy,
                    advanced: {
                      ...a,
                      flags: {
                        ...f,
                        p2p_only: p2p && f.p2p_only,
                        need_p2p: p2p && f.need_p2p,
                      },
                    },
                  })
                }
              />
              {p.p2p && (
                <>
                  <Toggle
                    name="按需建立直连"
                    value={p.lazy}
                    hint="有业务流量时再尝试直连。"
                    on={(lazy) =>
                      change({
                        lazy,
                        advanced: {
                          ...a,
                          flags: { ...f, p2p_only: !lazy && f.p2p_only },
                        },
                      })
                    }
                  />
                  <Toggle
                    name="仅使用直连"
                    value={f.p2p_only}
                    on={(v) =>
                      change({
                        lazy: !v && p.lazy,
                        advanced: { ...a, flags: { ...f, p2p_only: v } },
                      })
                    }
                  />
                  <Toggle
                    name="请求对端主动直连"
                    value={f.need_p2p}
                    on={(need_p2p) => setF({ need_p2p })}
                  />
                </>
              )}
              {toggle("latency", "延迟优先")}
              {toggle("private", "私有模式", "限制其他网络借用本机中转。")}
            </article>
            <h2>连接穿透</h2>
            <article>
              {toggle("udp", "UDP 打洞")}
              {toggle("tcp", "TCP 打洞", "可能增加心跳频率。")}
              {toggle("symmetric", "对称 NAT 打洞")}
              {toggle("upnp", "UPnP 端口映射")}
            </article>
          </>
        )}
        {tab === "nic" && (
          <article>
            <Toggle
              name="IPv6 传输"
              value={p.ipv6}
              on={(ipv6) =>
                change({ ipv6, advanced: { ...a, dhcpv6: a.dhcpv6 && ipv6 } })
              }
            />
            <Toggle
              name="绑定出站网卡"
              value={f.bind_device !== false}
              on={(bind_device) => setF({ bind_device })}
            />
            {field("mtu", "MTU · 400–1500", "", "number")}
            {select(
              "threads",
              "工作线程",
              Array.from({ length: 64 }, (_, i) => i + 1),
            )}
            <p>1 为单线程，适合移动设备。启用 IPv6 时 MTU 至少为 1280。</p>
          </article>
        )}
        {tab === "routes" && (
          <>
            <article>
              <Toggle
                name="手动指定路由"
                value={a.manual}
                hint={
                  a.manual
                    ? "留空时不接收对端子网。"
                    : "自动接收对端发布的路由。"
                }
                on={(manual) =>
                  change({
                    routes: manual ? p.routes : "",
                    advanced: { ...a, manual },
                  })
                }
              />
              {a.manual &&
                field(
                  "routes",
                  "访问网段 · 每行一个",
                  "192.168.80.0/24",
                  "multi",
                )}
            </article>
            <h2>共享本地子网</h2>
            <article>
              {field(
                "subnets",
                "共享网段 · 留空关闭",
                "192.168.50.0/24",
                "multi",
              )}
              <Toggle
                name="使用 smoltcp"
                value={f.use_smoltcp}
                on={(v) =>
                  setF({ use_smoltcp: v, proxy_forward_by_system: false })
                }
              />
              <Toggle
                name="系统转发"
                value={f.proxy_forward_by_system}
                hint="需另行配置系统路由和 IP 转发。"
                on={(v) =>
                  setF({ proxy_forward_by_system: v, use_smoltcp: false })
                }
              />
              <p>仅向可信网络开放你有权共享的网段。</p>
            </article>
          </>
        )}
        {tab === "exits" && (
          <>
            <article>
              <Toggle
                name="允许本机作为出口节点"
                value={f.enable_exit_node}
                on={(enable_exit_node) => setF({ enable_exit_node })}
                hint="其他节点可能使用手机流量，请仅对可信网络开放。"
              />
            </article>
            <h2>使用其他出口节点</h2>
            <article>
              {field(
                "exits",
                "虚拟 IP · 按优先级每行一个",
                "10.42.0.1",
                "multi",
              )}
              <p>留空关闭。Android 的实际转发范围由系统路由决定。</p>
            </article>
          </>
        )}
        {tab === "forwards" && (
          <article>
            {field("socks", "本机 SOCKS5 端口 · 0 为关闭", "", "number")}
          </article>
        )}
        {tab === "file" &&
          (row ? (
            <article>
              <h2>导出已保存的配置</h2>
              <p>
                包含网络及相关密钥，不包含手机省电设置。
                {changed ? "请先保存修改。" : ""}
              </p>
              <button
                class="add"
                disabled={changed}
                onClick={() => download(true)}
              >
                导出 TOML
              </button>
            </article>
          ) : (
            <>
              <p>
                导入只替换当前网络草稿，保留本机省电策略。保存前请检查路由、ACL、门户与出口权限。
              </p>
              {importing}
            </>
          ))}
        <Options
          key={tab}
          tab={tab}
          a={a}
          update={update}
          id={p.id}
          io={request}
          canExport={!!row && !changed}
        />
      </fieldset>
      <footer>
        {tab ? (
          <button class="primary" onClick={back} disabled={loading}>
            完成
          </button>
        ) : (
          <button
            class="primary"
            disabled={busy}
            onClick={() => {
              if (!p.remote && fixed && !p.ip) {
                warn("请填写静态 IPv4 地址");
                return;
              }
              save(p);
            }}
          >
            {row?.desired ? "保存并重启此网络" : "保存配置"}
          </button>
        )}
      </footer>
    </>
  );
}

function App() {
  const [data, set] = useState<View>(),
    [page, tab] = useState(0),
    [editing, edit] = useState<Row | null | undefined>(),
    [error, err] = useState(""),
    [busy, lock] = useState(false),
    [deleting, del] = useState<Row>();
  const pending = useRef(false);
  async function run(op = "list", id = "", profile?: Profile) {
    if (pending.current) return;
    pending.current = true;
    lock(true);
    try {
      const next = await request({ op, id, profile });
      set(next);
      err("");
      if (op === "save") {
        edit(undefined);
        tab(1);
        scrollTo(0, 0);
      }
      if (op === "delete") del(undefined);
    } catch (e) {
      err(String((e as Error).message));
    } finally {
      pending.current = false;
      lock(false);
    }
  }
  useEffect(() => {
    run();
  }, []);
  const rows = data?.rows || [],
    running = rows.filter((r) => r.running),
    wanted = rows.filter((r) => r.desired);
  useEffect(() => {
    if (editing !== undefined || !wanted.length || page === 1) return;
    const refresh = () => {
      if (!document.hidden) run();
    };
    const t = setInterval(refresh, 8000);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      clearInterval(t);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [editing, wanted.length, page]);
  const startEdit = (r: Row | null) => {
    err("");
    edit(r);
    scrollTo(0, 0);
  };
  function card(r: Row) {
    const p = r.profile;
    return (
      <article key={p.id}>
        <div class="row">
          <div class="name">
            <b>{p.name}</b>
            <small>
              {p.remote ? "远程下发" : p.network} · {p.host}
            </small>
          </div>
          <em class={r.ips.length ? "green" : ""}>
            {r.ips.length
              ? "网卡就绪"
              : r.running
                ? "核心运行中"
                : r.desired
                  ? "等待中"
                  : "已停止"}
          </em>
        </div>
        {r.running && page === 0 && (
          <>
            <div class="ip">{r.ips.join(" · ") || "等待虚拟地址"}</div>
            <small>
              ↓ {bytes(r.bytes[0])}　↑ {bytes(r.bytes[1])}　
              {duration(r.seconds || 0)}
            </small>
            <div class="nodes">
              在线对端 {r.peers.length}
              {r.peers.length > 0 && (
                <small>Peer ID　{r.peers.join(" · ")}</small>
              )}
            </div>
          </>
        )}
        {!r.running && r.status && <p>{r.status}</p>}
        <small class="mode">
          <Icon i={3} />
          {modeNames[p.mode]}
          {r.running &&
            p.mode === "smart" &&
            " · " + (["正常", "轻度省电", "深度省电"][r.power] || "正常")}
          {p.mode === "manual"
            ? " · " + p.idle + " 分钟"
            : p.boot
              ? " · 开机连接"
              : ""}
          {p.wifi ? " · 仅 Wi-Fi" : ""}
        </small>
        <div class="actions">
          <button
            disabled={busy}
            class={r.desired ? "red" : "primary"}
            onClick={() => run(r.desired ? "stop" : "start", p.id)}
          >
            {r.desired ? "断开" : "连接"}
          </button>
          {r.running && (
            <button disabled={busy} onClick={() => run("restart", p.id)}>
              重连
            </button>
          )}
          <button onClick={() => startEdit(r)}>编辑</button>
          {page === 1 && !r.desired && (
            <button class="red" onClick={() => del(r)}>
              删除
            </button>
          )}
        </div>
      </article>
    );
  }
  return (
    <>
      {error && (
        <button role="alert" onClick={() => err("")}>
          {error}　×
        </button>
      )}
      {editing !== undefined ? (
        <Editor
          row={editing}
          rows={rows}
          busy={busy}
          save={(p) => run("save", p.id, p)}
          close={() => {
            edit(undefined);
            err("");
            scrollTo(0, 0);
          }}
        />
      ) : (
        <>
          <header>
            <span class="brand">
              <Icon i={1} />
              {document.title}
            </span>
            <button
              class="icon"
              aria-label="刷新"
              disabled={busy}
              onClick={() => run()}
            >
              <Icon i={4} />
            </button>
          </header>
          {data?.issue && <p class="warning">{data.issue}</p>}
          {!data ? (
            <article>
              <h2>{busy ? "正在读取模块…" : "管理器未连接"}</h2>
              <p>首次安装后请重启，并从支持模块 WebUI 的管理器打开。</p>
              <button onClick={() => run()}>重新检查</button>
            </article>
          ) : (
            <>
              {page === 0 && (
                <>
                  <section>
                    <Icon i={1} />
                    <small>
                      {data.wake ? "充电唤醒中" : "允许系统休眠"}　
                      {data.battery !== null ? data.battery + "%" : ""}
                    </small>
                    <h1>
                      {running.length
                        ? running.length + " 个网络运行中"
                        : wanted.length
                          ? "等待运行条件"
                          : "尚未连接"}
                    </h1>
                    <small>
                      {rows.length} 个配置　·　
                      {running.reduce((n, r) => n + r.peers.length, 0)}{" "}
                      个在线对端
                    </small>
                  </section>
                  <div class="bar">
                    <h2>{wanted.length ? "运行与等待" : "可用配置"}</h2>
                    <button class="minor" onClick={() => startEdit(null)}>
                      ＋ 新建网络
                    </button>
                  </div>
                  {(wanted.length ? wanted : rows).map(card)}
                  {wanted.length > 0 && wanted.length < rows.length && (
                    <button class="wide" onClick={() => tab(1)}>
                      管理全部 {rows.length} 个网络 ›
                    </button>
                  )}
                </>
              )}
              {page === 1 && (
                <>
                  <div class="bar">
                    <h1>我的网络</h1>
                    <button class="minor" onClick={() => startEdit(null)}>
                      ＋ 新建网络
                    </button>
                  </div>
                  {rows.map(card)}
                </>
              )}
              {page !== 2 && !rows.length && (
                <article class="empty">
                  <Icon i={3} />
                  <h2>添加第一个网络</h2>
                  <p>
                    选择本地配置或远程下发。默认启用智能省电，息屏空闲时减少连接维护。
                  </p>
                  <button class="primary" onClick={() => startEdit(null)}>
                    新建配置
                  </button>
                </article>
              )}
              {page === 2 && (
                <>
                  <h1>运行记录</h1>
                  <p>每个配置仅保留最近 40 条事件，管理器重启后清空。</p>
                  {rows.map((r) => (
                    <article>
                      <h2>{r.profile.name}</h2>
                      {r.events.length ? (
                        [...r.events].reverse().map(([t, s]) => (
                          <div class="row">
                            <small>
                              {new Date(t * 1000).toLocaleTimeString("zh-CN", {
                                hour12: false,
                              })}
                            </small>
                            {s}
                          </div>
                        ))
                      ) : (
                        <p>暂无事件</p>
                      )}
                    </article>
                  ))}
                  <p>{document.title} {version} · Core 2.7.2 移动版</p>
                </>
              )}
            </>
          )}
          <nav>
            {["概览", "我的网络", "运行记录"].map((label, i) => (
              <button
                aria-current={page === i}
                onClick={() => {
                  tab(i);
                  scrollTo(0, 0);
                }}
              >
                <Icon i={i} />
                {label}
              </button>
            ))}
          </nav>
          {deleting && (
            <div class="modal">
              <article>
                <h2>删除「{deleting.profile.name}」？</h2>
                <p>本机保存的配置和密钥将一起删除。</p>
                <div class="actions">
                  <button onClick={() => del(undefined)}>取消</button>
                  <button
                    class="red"
                    disabled={busy}
                    onClick={() => run("delete", deleting.profile.id)}
                  >
                    确认删除
                  </button>
                </div>
              </article>
            </div>
          )}
        </>
      )}
    </>
  );
}
render(<App />, document.querySelector("#app")!);
