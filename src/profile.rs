use anyhow::Context;
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr},
};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub advanced: crate::advanced::Advanced,
    pub id: String,
    pub name: String,
    pub host: String,
    pub remote: bool,
    pub server: String,
    pub machine: String,
    pub network: String,
    pub secret: String,
    pub ip: String,
    pub peers: String,
    pub listeners: String,
    pub subnets: String,
    pub routes: String,
    pub exits: String,
    pub socks: u16,
    pub mtu: u16,
    pub protocol: String,
    pub threads: u8,
    pub ipv6: bool,
    pub private: bool,
    pub latency: bool,
    pub lazy: bool,
    pub tcp: bool,
    pub udp: bool,
    pub symmetric: bool,
    pub p2p: bool,
    pub upnp: bool,
    pub mode: String,
    pub idle: u32,
    pub boot: bool,
    pub wifi: bool,
    pub battery: u8,
}

pub fn lines(s: &str) -> impl Iterator<Item = &str> {
    s.lines().map(str::trim).filter(|s| !s.is_empty())
}
pub fn cidr(s: &str) -> Result<(u32, u32)> {
    let (ip, bits) = s
        .split_once('/')
        .ok_or_else(|| anyhow::anyhow!("IPv4 地址需带前缀，例如 10.42.0.2/24"))?;
    let bits: u32 = bits.parse().unwrap_or(99);
    ensure!((1..=32).contains(&bits), "IPv4 前缀须为 1–32");
    let ip: u32 = ip
        .parse::<Ipv4Addr>()
        .map_err(|_| anyhow::anyhow!("IPv4 地址格式错误"))?
        .into();
    let mask = u32::MAX << (32 - bits);
    Ok((ip & mask, ip | !mask))
}
pub fn endpoint(s: &str, listen: bool) -> Result<Url> {
    let url = Url::parse(s).map_err(|_| anyhow::anyhow!("地址格式错误，请填写完整协议和端口"))?;
    ensure!(
        matches!(url.scheme(), "tcp" | "udp" | "wg" | "ws" | "wss" | "quic")
            && url.host().is_some()
            && url.port_or_known_default().unwrap_or(0) > 0
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && !s.chars().any(char::is_whitespace),
        "地址需包含支持的协议、主机和端口"
    );
    if listen {
        ensure!(
            url.host_str()
                .is_some_and(|h| h.trim_matches(&['[', ']'][..]).parse::<IpAddr>().is_ok()),
            "监听地址请使用 IP"
        );
    }
    Ok(url)
}
impl Profile {
    pub fn device(&self) -> String {
        format!("em{}", self.id.chars().take(10).collect::<String>())
    }
    pub fn public(&self) -> Value {
        let mut v = json!(self);
        v["hasSecret"] = json!(!self.secret.is_empty());
        v["hasServer"] = json!(!self.server.is_empty());
        v["secret"] = json!("");
        v["server"] = json!("");
        v["advanced"]["portal"]["wireguard_private_key"] = json!("");
        for g in v["advanced"]["acl"]["group"]["declares"]
            .as_array_mut()
            .unwrap()
        {
            g["group_secret"] = json!("");
        }
        if !self.routes.trim().is_empty() {
            v["advanced"]["manual"] = json!(true);
        }
        v
    }
    pub fn normalize(&mut self, old: Option<&Profile>) -> Result<()> {
        self.name = self.name.trim().to_string();
        self.host = self.host.trim().to_string();
        ensure!(
            !self.name.is_empty()
                && self.name.len() <= 96
                && !self.name.chars().any(char::is_control),
            "请填写配置名称（最多 96 字节）"
        );
        ensure!(
            !self.host.is_empty()
                && self.host.len() <= 63
                && self
                    .host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)),
            "设备名限英文、数字、点、横线和下划线"
        );
        ensure!(
            matches!(self.mode.as_str(), "smart" | "manual" | "daily" | "charge")
                && [5, 10, 15, 30, 60, 120, 240].contains(&self.idle)
                && self.battery <= 80,
            "省电策略参数无效"
        );
        if self.mode == "manual" {
            self.boot = false
        }
        if let Some(p) = old {
            ensure!(self.remote == p.remote, "请新建另一种类型的网络");
            if self.secret.is_empty() {
                self.secret = p.secret.clone()
            }
            if self.server.is_empty() {
                self.server = p.server.clone()
            }
        }
        if self.remote {
            self.secret.clear();
            self.advanced = Default::default();
            ensure!(self.server.len() <= 2048, "服务器地址过长");
            let url = endpoint(&self.server, false)?;
            ensure!(
                url.path_segments()
                    .and_then(|mut it| it.next_back())
                    .is_some_and(|t| !t.is_empty()),
                "配置服务器地址末尾需要设备注册令牌"
            );
            self.peers.clear();
            self.listeners.clear();
            self.network.clear();
            self.ip.clear();
            self.routes.clear();
            self.exits.clear();
            self.subnets.clear();
            ensure!(
                self.machine.len() <= 100
                    && self
                        .machine
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)),
                "设备标识格式无效"
            );
            if self.machine.is_empty() {
                self.machine = format!("mobile-{}", self.id)
            }
            return Ok(());
        }
        self.server.clear();
        self.advanced.normalize(old.map(|q| &q.advanced))?;
        let a = &self.advanced;
        ensure!(!a.dhcpv6 || self.ipv6, "自动分配虚拟 IPv6 需要开启 IPv6");
        ensure!(
            !a.flags.p2p_only || self.p2p && !self.lazy,
            "仅直连与禁用 P2P 或按需直连冲突"
        );
        ensure!(
            !a.flags.need_p2p || self.p2p,
            "请求对端主动直连需要启用 P2P"
        );
        if !self.p2p {
            self.lazy = false;
        }
        let addr = self.ip.split('/').next().unwrap_or_default();
        ensure!(
            !a.portal
                .clients
                .iter()
                .any(|c| c.virtual_ip.split('/').next() == Some(addr)),
            "WireGuard 客户端与本机地址冲突"
        );
        ensure!(!lines(&self.exits).any(|x| x == addr), "出口节点不能是自己");

        ensure!(
            !self.network.trim().is_empty()
                && self.network.len() <= 128
                && !self.secret.is_empty()
                && self.secret.len() <= 512,
            "请填写网络名和网络密钥"
        );
        ensure!(
            (400..=1500).contains(&self.mtu)
                && (!self.ipv6 || self.mtu >= 1280)
                && (1..=64).contains(&self.threads),
            "检查 MTU（IPv6 至少 1280）和线程数"
        );
        ensure!(
            matches!(
                self.protocol.as_str(),
                "tcp" | "udp" | "wg" | "ws" | "wss" | "quic"
            ),
            "首选协议无效"
        );
        if !self.ip.is_empty() {
            let (start, end) = cidr(&self.ip)?;
            let ip = self.ip.split('/').next().unwrap().parse::<Ipv4Addr>()?;
            ensure!(
                !ip.is_unspecified()
                    && !ip.is_loopback()
                    && !ip.is_multicast()
                    && (end - start < 2 || u32::from(ip) != start && u32::from(ip) != end),
                "请填写可分配的虚拟主机地址"
            );
        }
        ensure!(lines(&self.peers).count() <= 128, "初始节点最多 128 个");
        for s in lines(&self.peers) {
            if s.starts_with("derp://") {
                let u = Url::parse(s).context("DERP 节点地址无效")?;
                ensure!(
                    u.host().is_some()
                        && u.username().is_empty()
                        && u.password().is_none()
                        && matches!(u.path(), "" | "/")
                        && u.port() != Some(0)
                        && u.fragment().is_none()
                        && u.query().is_none(),
                    "DERP 节点仅填写域名和端口"
                );
                ensure!(self.advanced.secure, "DERP 需要开启安全模式");
                ensure!(
                    (3..=64).contains(&self.network.chars().count())
                        && !matches!(
                            self.network.to_lowercase().as_str(),
                            "default" | "easytier" | "mesh" | "network" | "test" | "vpn"
                        ),
                    "DERP 请使用 3–64 个字符的非常用网络名称"
                );
                let k = &self.secret;
                ensure!(
                    k.len() >= 16
                        && [
                            k.chars().any(char::is_lowercase),
                            k.chars().any(char::is_uppercase),
                            k.chars().any(char::is_numeric),
                            k.chars().any(|c| !c.is_alphanumeric())
                        ]
                        .iter()
                        .filter(|x| **x)
                        .count()
                            >= 2,
                    "DERP 需要至少 16 字节且含两类字符的密钥"
                );
            } else {
                endpoint(s, false)?;
            }
        }
        for s in lines(&self.listeners) {
            endpoint(s, true)?;
        }
        ensure!(
            lines(&self.peers).next().is_some() || lines(&self.listeners).next().is_some(),
            "至少填写一个初始节点或监听地址"
        );
        for s in lines(&self.subnets).chain(lines(&self.routes)) {
            let (first, _) = cidr(s)?;
            ensure!(
                s.starts_with(&format!("{}/", Ipv4Addr::from(first))),
                "子网和路由请使用网段起始地址"
            )
        }
        for s in lines(&self.exits) {
            ensure!(s.parse::<IpAddr>().is_ok(), "出口节点请填写虚拟 IP")
        }
        self.ports()?;
        Ok(())
    }
    pub fn ports(&self) -> Result<BTreeSet<(bool, u16)>> {
        let mut ports = BTreeSet::new();
        if self.remote {
            return Ok(ports);
        }
        if self.socks != 0 {
            ensure!(self.socks >= 1024, "SOCKS5 端口须大于 1023");
            ports.insert((true, self.socks));
        }
        for l in lines(&self.listeners) {
            let u = endpoint(l, true)?;
            let p = u.port_or_known_default().unwrap_or_default();
            ensure!(p >= 1024, "监听端口须大于 1023");
            ensure!(
                ports.insert((matches!(u.scheme(), "tcp" | "ws" | "wss"), p)),
                "同一传输协议的监听端口重复"
            );
        }
        self.advanced.ports(&mut ports)?;
        Ok(ports)
    }
    pub fn compatible(&self, b: &Profile) -> Result<()> {
        if b.remote || self.remote {
            ensure!(
                !(self.remote && b.remote && self.machine == b.machine),
                "远程设备标识重复"
            );
            return Ok(());
        }
        ensure!(self.network != b.network, "同一网络已存在，请编辑原配置");
        ensure!(
            self.ports()?.is_disjoint(&b.ports()?),
            "监听或代理端口与「{}」冲突",
            b.name
        );
        for x in lines(&self.ip).chain(lines(&self.routes)) {
            for y in lines(&b.ip).chain(lines(&b.routes)) {
                let (a1, a2) = cidr(x)?;
                let (b1, b2) = cidr(y)?;
                if a1 <= b2 && b1 <= a2 {
                    bail!("网段与「{}」重叠", b.name)
                }
            }
        }
        Ok(())
    }
    pub fn toml(&self) -> Result<String> {
        self.render(false)
    }
    pub fn render(&self, export: bool) -> Result<String> {
        let mut v = json!({
 "instance_name":self.device(),"hostname":self.host,"dhcp":self.ip.is_empty(),
 "network_identity":{"network_name":self.network,"network_secret":self.secret},
 "listeners":lines(&self.listeners).collect::<Vec<_>>(),
 "peer":lines(&self.peers).map(|uri|json!({"uri":uri})).collect::<Vec<_>>(),
 "exit_nodes":lines(&self.exits).collect::<Vec<_>>(),
 "proxy_network":lines(&self.subnets).map(|cidr|json!({"cidr":cidr})).collect::<Vec<_>>(),
 "flags":{"dev_name":self.device(),"mtu":self.mtu,"enable_encryption":true,
 "multi_thread":self.threads>1,"multi_thread_count":self.threads,
 "enable_ipv6":self.ipv6,"private_mode":self.private,"latency_first":self.latency,
 "lazy_p2p":self.lazy,"disable_p2p":!self.p2p,"disable_tcp_hole_punching":!self.tcp,
 "disable_udp_hole_punching":!self.udp,"disable_sym_hole_punching":!self.symmetric,
 "disable_upnp":!self.upnp,"default_protocol":self.protocol,"relay_network_whitelist":""}});
        if !self.ip.is_empty() {
            v["ipv4"] = json!(self.ip);
        }
        if self.advanced.manual || !self.routes.trim().is_empty() {
            v["routes"] = json!(lines(&self.routes).collect::<Vec<_>>());
        }
        if self.socks != 0 {
            v["socks5_proxy"] = json!(format!("socks5://127.0.0.1:{}", self.socks));
        }
        self.advanced.emit(&mut v, export);
        if export {
            v["instance_name"] = json!(self.name);
            v["flags"].as_object_mut().unwrap().remove("dev_name");
        }
        crate::advanced::clean(&mut v);
        Ok(toml::to_string(&v)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Profile {
        Profile {
            id: "1234567890abcdef".into(),
            name: "家庭".into(),
            network: "home".into(),
            secret: "test-secret".into(),
            host: "android".into(),
            listeners: "tcp://0.0.0.0:11010\nudp://0.0.0.0:11010".into(),
            ip: "10.30.1.2/24".into(),
            mode: "manual".into(),
            idle: 30,
            mtu: 1380,
            threads: 2,
            protocol: "udp".into(),
            ..Default::default()
        }
    }
    #[test]
    fn saves_settings_omits_secret() {
        let mut p = base();
        p.boot = true;
        p.p2p = true;
        p.lazy = true;
        p.socks = 1080;
        p.subnets = "192.168.33.0/24".into();
        p.normalize(None).unwrap();
        assert!(!p.boot);
        let t: toml::Value = toml::from_str(&p.toml().unwrap()).unwrap();
        assert_eq!(t["flags"]["lazy_p2p"].as_bool(), Some(true));
        assert_eq!(t["socks5_proxy"].as_str(), Some("socks5://127.0.0.1:1080"));
        assert!(!p.public().to_string().contains(&p.secret));
        let mut next = p.clone();
        next.secret.clear();
        next.normalize(Some(&p)).unwrap();
        assert_eq!(next.secret, p.secret);
    }
    #[test]
    fn conflicts() {
        let p = base();
        let mut q = p.clone();
        q.network = "office".into();
        q.ip = "10.30.1.222/25".into();
        q.listeners = "udp://0.0.0.0:11011".into();
        assert!(p.compatible(&q).is_err());
        q.ip = "10.30.2.1/24".into();
        assert!(p.compatible(&q).is_ok());
        q.socks = 11010;
        assert!(p.compatible(&q).is_err());
    }
    #[test]
    fn remote() {
        let mut p = base();
        p.remote = true;
        p.server = "udp://server.example:22020".into();
        assert!(p.normalize(None).is_err());
        p.server.push_str("/sample-registration");
        p.normalize(None).unwrap();
        assert!(p.secret.is_empty());
        assert!(!p.machine.is_empty());
        assert!(!p.public().to_string().contains("sample-registration"));
    }
    #[test]
    fn invalid() {
        for bad in [
            "10.2.1.0/24",
            "10.2.1.255/24",
            "10.2.1.2/0",
            "127.0.0.1/8",
            "bad",
        ] {
            let mut p = base();
            p.ip = bad.into();
            assert!(p.normalize(None).is_err())
        }
        let mut p = base();
        p.peers = "file:///no".into();
        assert!(p.normalize(None).is_err())
    }
}
