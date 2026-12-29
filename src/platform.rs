use anyhow::{ensure, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::CStr,
    fs,
    net::Ipv4Addr,
    process::Command,
};

pub fn android() -> bool {
    std::path::Path::new("/system/bin/getprop").exists()
}
pub fn interfaces() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    unsafe {
        let mut first = std::ptr::null_mut();
        if libc::getifaddrs(&mut first) != 0 {
            return out;
        }
        let mut p = first;
        while !p.is_null() {
            let a = &*p;
            if !a.ifa_addr.is_null() && (*a.ifa_addr).sa_family as i32 == libc::AF_INET {
                let ip = &*(a.ifa_addr as *const libc::sockaddr_in);
                out.insert(
                    CStr::from_ptr(a.ifa_name).to_string_lossy().into_owned(),
                    Ipv4Addr::from(ip.sin_addr.s_addr.to_ne_bytes()).to_string(),
                );
            }
            p = a.ifa_next;
        }
        libc::freeifaddrs(first);
    }
    out
}
pub fn safe_device(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 15
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        && s != "."
        && s != ".."
}
pub fn tun(s: &str) -> bool {
    safe_device(s) && std::path::Path::new(&format!("/sys/class/net/{s}/tun_flags")).exists()
}
pub fn counters(devs: &BTreeSet<String>) -> [u64; 2] {
    let mut total = [0u64; 2];
    for dev in devs.iter().filter(|d| safe_device(d)) {
        for (i, key) in ["rx_bytes", "tx_bytes"].iter().enumerate() {
            total[i] = total[i].saturating_add(
                fs::read_to_string(format!("/sys/class/net/{dev}/statistics/{key}"))
                    .ok()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0),
            )
        }
    }
    total
}
pub fn tun_path() -> Result<()> {
    if !android() {
        return Ok(());
    }
    let p = std::path::Path::new("/dev/net/tun");
    if !p.exists() && std::path::Path::new("/dev/tun").exists() {
        fs::create_dir_all("/dev/net")?;
        std::os::unix::fs::symlink("/dev/tun", p)?;
    }
    ensure!(p.exists(), "系统没有可用的 TUN 设备");
    Ok(())
}
pub fn battery() -> (bool, Option<u8>) {
    let read = |key: &str| {
        fs::read_to_string(format!("/sys/class/power_supply/battery/{key}")).unwrap_or_default()
    };
    (
        matches!(read("status").trim(), "Charging" | "Full"),
        read("capacity").trim().parse().ok(),
    )
}
pub fn wake(on: bool) -> bool {
    if !android() {
        return false;
    }
    let (path, v) = if on {
        ("wake_lock", "EasyTierMagiskModule.charging 120000000000")
    } else {
        ("wake_unlock", "EasyTierMagiskModule.charging")
    };
    fs::write(format!("/sys/power/{path}"), v).is_ok()
}
fn active_wifi(data: &str) -> bool {
    let Some(id) = data.lines().find_map(|l| {
        l.trim()
            .strip_prefix("Active default network:")
            .map(str::trim)
    }) else {
        return false;
    };
    if id.parse::<u32>().is_err() {
        return false;
    }
    data.lines().any(|l| {
        l.contains("NetworkAgentInfo")
            && l.contains(&format!("network{{{id}}}"))
            && (l.contains("Transports: WIFI") || l.contains("WIFI CONNECTED"))
            && !l.contains("Transports: CELLULAR")
    })
}
pub fn wifi() -> bool {
    if !android() {
        return false;
    }
    Command::new("/system/bin/dumpsys")
        .args(["-t", "3", "connectivity"])
        .output()
        .is_ok_and(|r| active_wifi(&String::from_utf8_lossy(&r.stdout)))
}
// Only route prefixes actually installed by our TUN. Never redirect Android's default network.
pub fn prefixes(devs: &BTreeSet<String>) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    if android() {
        for d in devs.iter().filter(|d| tun(d)) {
            if let Ok(o) = Command::new("/system/bin/ip")
                .args(["-4", "route", "show", "table", "main", "dev", d])
                .output()
            {
                for l in String::from_utf8_lossy(&o.stdout).lines() {
                    if let Some(t) = l.split_whitespace().next() {
                        if crate::profile::cidr(t).is_ok() {
                            set.insert(t.to_owned());
                        } else if t.parse::<Ipv4Addr>().is_ok() {
                            set.insert(format!("{t}/32"));
                        }
                    }
                }
            }
        }
    }
    set
}
pub fn rule(add: bool, prefix: &str) -> bool {
    if !android() || crate::profile::cidr(prefix).is_err() {
        return false;
    }
    Command::new("/system/bin/ip")
        .args([
            "-4",
            "rule",
            if add { "add" } else { "del" },
            "priority",
            "17863",
            "to",
            prefix,
            "lookup",
            "main",
        ])
        .status()
        .is_ok_and(|s| s.success())
}
#[cfg(target_os = "linux")]
pub fn watch(tx: std::sync::mpsc::Sender<crate::Event>) {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    unsafe {
        let fd = libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_RAW | libc::SOCK_CLOEXEC,
            libc::NETLINK_ROUTE,
        );
        if fd < 0 {
            return;
        }
        let mut sock = fs::File::from_raw_fd(fd);
        let mut sa: libc::sockaddr_nl = std::mem::zeroed();
        sa.nl_family = libc::AF_NETLINK as _;
        sa.nl_groups = 1 | 0x10 | 0x40;
        if libc::bind(fd, &sa as *const _ as _, std::mem::size_of_val(&sa) as _) != 0 {
            return;
        }
        let mut buf = [0; 8192];
        while let Ok(n) = sock.read(&mut buf) {
            if n == 0 || tx.send(crate::Event::Change).is_err() {
                break;
            }
        }
    }
}
#[cfg(not(target_os = "linux"))]
pub fn watch(_: std::sync::mpsc::Sender<crate::Event>) {}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wifi_detect() {
        assert!(active_wifi(
            "Active default network: 105\nNetworkAgentInfo{network{105} Transports: WIFI}"
        ));
        assert!(!active_wifi(
            "Active default network: 104\nNetworkAgentInfo{network{105} Transports: WIFI}"
        ));
        assert!(!active_wifi("no state"));
    }
}

// Android reports a global wakefulness state before the per-display groups.
// Ambiguous output must never cause the manager to enter a lower power state.
fn screen_state(data: &str) -> Option<bool> {
    let state = data
        .lines()
        .find_map(|line| line.trim().strip_prefix("mWakefulness="))?;
    match state.split_whitespace().next()? {
        "Awake" | "Dreaming" => Some(true),
        "Asleep" | "Dozing" => Some(false),
        _ => None,
    }
}
pub fn interactive() -> Option<bool> {
    if !android() {
        return None;
    }
    let o = Command::new("/system/bin/dumpsys")
        .args(["-t", "2", "power"])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    screen_state(&String::from_utf8_lossy(&o.stdout))
}

// Elapsed time includes suspend and is unaffected by changes to the wall clock.
#[cfg(target_os = "linux")]
pub fn elapsed() -> u64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) } == 0 {
        t.tv_sec as u64
    } else {
        0
    }
}
#[cfg(not(target_os = "linux"))]
pub fn elapsed() -> u64 {
    0
}

#[test]
fn power_states() {
    for (s, on) in [
        ("Asleep", false),
        ("Dozing", false),
        ("Awake", true),
        ("Dreaming", true),
    ] {
        assert_eq!(
            screen_state(&format!("Power\n  mWakefulness={s}\n  mWakefulness=Asleep")),
            Some(on)
        );
    }
    assert_eq!(screen_state("Permission denied"), None);
    assert_eq!(screen_state("mWakefulness=Unknown"), None);
}
