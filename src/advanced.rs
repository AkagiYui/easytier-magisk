use super::profile::{cidr, endpoint, lines, Profile};
use anyhow::{anyhow, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};

macro_rules! model {
 ($name:ident {$($field:ident : $ty:ty),* $(,)?}) => {
  #[derive(Clone,Default,Debug,Serialize,Deserialize)]
  #[serde(default,deny_unknown_fields)]
  pub struct $name {$(pub $field:$ty),*}
 }
}
model!(Advanced{
 secure:bool,dhcpv6:bool,mapped:String,manual:bool,flags:Flags,
 dns:Dns,forwards:Vec<Forward>,portal:Portal,acl:Acl
});
model!(Flags{
 p2p_only:bool,need_p2p:bool,disable_relay_data:bool,relay_all_peer_rpc:bool,
 enable_udp_fec:bool,enable_udp_fec_kcp:bool,enable_udp_fec_quic:bool,
 enable_kcp_proxy:bool,enable_quic_proxy:bool,disable_kcp_input:bool,disable_quic_input:bool,
 use_smoltcp:bool,proxy_forward_by_system:bool,accept_dns:bool,enable_exit_node:bool,
 relay_network_whitelist:String,data_compress_algo:String,bind_device:Option<bool>,
 foreign_relay_bps_limit:u64,instance_recv_bps_limit:u64
});
model!(Forward {
    bind_addr: String,
    dst_addr: String,
    proto: String,
    comment: String
});
model!(Dns{domain:String,zone:Vec<Zone>});
model!(Zone{origin:String,ttl:Option<u32>,records:Vec<Record>});
model!(Record{name:String,r#type:String,value:String,ttl:Option<u32>});
model!(Portal{enabled:bool,wireguard_listen:String,wireguard_private_key:String,clients:Vec<Client>});
model!(Client{name:String,virtual_ip:String,groups:Vec<String>});
model!(Acl{chains:Vec<Chain>,group:Groups});
model!(Groups{declares:Vec<Group>,members:Vec<String>});
model!(Group {
    group_name: String,
    group_secret: String
});
model!(Chain{name:String,chain_type:u8,description:String,enabled:bool,default_action:u8,rules:Vec<Rule>});
model!(Rule{
 name:String,description:String,priority:u16,enabled:bool,protocol:u8,
 ports:Vec<String>,source_ips:Vec<String>,destination_ips:Vec<String>,source_ports:Vec<String>,
 action:u8,rate_limit:u32,burst_limit:u32,stateful:bool,source_groups:Vec<String>,destination_groups:Vec<String>
});

fn label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
fn domain(s: &str) -> bool {
    s.len() <= 253 && s.trim_end_matches('.').split('.').all(label)
}
fn groups(v: &[String], declared: &BTreeSet<String>) -> Result<()> {
    ensure!(
        v.iter().all(|g| declared.contains(g))
            && v.iter().collect::<BTreeSet<_>>().len() == v.len(),
        "ACL 引用的组必须已声明且不重复"
    );
    Ok(())
}
fn addr(s: &str) -> Result<SocketAddr> {
    let a = s.parse::<SocketAddr>().context("地址需包含 IP 和端口")?;
    ensure!(
        a.port() > 0 && !a.ip().is_multicast(),
        "无效的监听或目标端口"
    );
    Ok(a)
}
fn acl_ip(s: &str) -> bool {
    if let Some((ip, b)) = s.split_once('/') {
        let Ok(bits) = b.parse::<u32>() else {
            return false;
        };
        return match ip.parse::<IpAddr>() {
            Ok(IpAddr::V4(a)) => bits <= 32 && u32::from(a).trailing_zeros() >= 32 - bits,
            Ok(IpAddr::V6(a)) => bits <= 128 && u128::from(a).trailing_zeros() >= 128 - bits,
            _ => false,
        };
    }
    s.parse::<IpAddr>().is_ok()
}
fn port_range(s: &str) -> bool {
    let (a, b) = s.split_once('-').unwrap_or((s, s));
    matches!((a.parse::<u16>(),b.parse::<u16>()),(Ok(x),Ok(y)) if x<=y)
}
impl Advanced {
    pub fn normalize(&mut self, old: Option<&Self>) -> Result<()> {
        let f = &self.flags;
        ensure!(
            !(f.use_smoltcp && f.proxy_forward_by_system),
            "转发模式只能选一种"
        );
        ensure!(
            !(f.enable_kcp_proxy && f.enable_quic_proxy),
            "KCP 和 QUIC 代理不能同时开启"
        );
        ensure!(
            matches!(f.data_compress_algo.as_str(), "" | "None" | "Lzo" | "Zstd"),
            "压缩方式无效"
        );
        ensure!(
            f.instance_recv_bps_limit <= 9007199254740991
                && f.foreign_relay_bps_limit <= 9007199254740991,
            "限速数值过大"
        );
        ensure!(
            f.relay_network_whitelist.len() <= 3200
                && !f.relay_network_whitelist.chars().any(char::is_control),
            "中转白名单请用空格分隔"
        );
        for m in lines(&self.mapped) {
            endpoint(m, false)?;
        }
        ensure!(lines(&self.mapped).count() <= 8, "最多 8 个映射地址");
        ensure!(
            self.dns.domain.is_empty() || domain(&self.dns.domain),
            "Magic DNS 域名无效"
        );
        let mut zones = BTreeSet::new();
        for z in &self.dns.zone {
            ensure!(
                domain(&z.origin) && zones.insert(z.origin.trim_end_matches('.').to_lowercase()),
                "DNS 区域无效或重复"
            );
            for r in &z.records {
                ensure!(!r.name.trim().is_empty()&&!r.value.trim().is_empty()&&"A NS CNAME SOA PTR HINFO MX TXT AAAA SRV NAPTR CERT SSHFP TLSA CSYNC SVCB HTTPS OPENPGPKEY CAA ANAME".split_whitespace().any(|v|v==r.r#type),"请检查 DNS 记录的名称、类型和值");
                ensure!(
                    r.r#type != "A" || r.value.parse::<Ipv4Addr>().is_ok(),
                    "A 记录需要 IPv4 地址"
                );
                ensure!(
                    r.r#type != "AAAA" || r.value.parse::<std::net::Ipv6Addr>().is_ok(),
                    "AAAA 记录需要 IPv6 地址"
                );
            }
        }
        let mut declared = BTreeSet::new();
        for g in &mut self.acl.group.declares {
            let n = &g.group_name;
            ensure!(
                !n.is_empty()
                    && n.len() <= 100
                    && !n.contains([',', '，'])
                    && !n.chars().any(char::is_whitespace)
                    && declared.insert(n.clone()),
                "ACL 组名不能为空、重复或包含空格"
            );
            if g.group_secret.is_empty() {
                if let Some(o) =
                    old.and_then(|p| p.acl.group.declares.iter().find(|i| i.group_name == *n))
                {
                    g.group_secret = o.group_secret.clone()
                }
            }
            ensure!(
                !g.group_secret.is_empty() && g.group_secret.len() <= 256,
                "新增或改名的 ACL 组需填写组密钥"
            );
        }
        groups(&self.acl.group.members, &declared)?;
        for c in &self.acl.chains {
            ensure!(
                (1..=3).contains(&c.chain_type)
                    && c.default_action <= 2
                    && !c.name.trim().is_empty(),
                "请检查规则链名称、方向和默认动作"
            );
            for r in &c.rules {
                ensure!(
                    (1..=5).contains(&r.protocol) && r.action <= 2,
                    "ACL 协议或动作无效"
                );
                ensure!(
                    r.source_ips
                        .iter()
                        .chain(&r.destination_ips)
                        .all(|s| acl_ip(s)),
                    "ACL 地址必须是 IP 或规范网段"
                );
                ensure!(
                    r.ports.iter().chain(&r.source_ports).all(|s| port_range(s)),
                    "ACL 端口应为 0–65535 或起止范围"
                );
                groups(&r.source_groups, &declared)?;
                groups(&r.destination_groups, &declared)?;
            }
        }
        let p = &mut self.portal;
        if p.wireguard_private_key.is_empty() {
            if let Some(o) = old {
                p.wireguard_private_key = o.portal.wireguard_private_key.clone()
            }
            if p.enabled && p.wireguard_private_key.is_empty() {
                let mut key = [0u8; 32];
                File::open("/dev/urandom")?.read_exact(&mut key)?;
                p.wireguard_private_key = STANDARD.encode(key);
            }
        }
        if !p.wireguard_private_key.is_empty() {
            p.key()?;
        }
        if p.enabled || !p.clients.is_empty() || !p.wireguard_listen.is_empty() {
            ensure!(
                addr(&p.wireguard_listen)?.port() >= 1024,
                "WireGuard 请使用 1024 以上端口"
            )
        }
        ensure!(p.clients.len() <= 64, "最多 64 个门户客户端");
        let mut names = BTreeSet::new();
        let mut ips = BTreeSet::new();
        for c in &p.clients {
            ensure!(
                label(&c.name) && names.insert(&c.name),
                "客户端名称需唯一，仅使用英文、数字和内部连字符"
            );
            let (a, b) = cidr(&c.virtual_ip)?;
            let ip = c
                .virtual_ip
                .split('/')
                .next()
                .unwrap()
                .parse::<Ipv4Addr>()?;
            ensure!(
                a < u32::from(ip)
                    && u32::from(ip) < b
                    && ips.insert(ip)
                    && !ip.is_loopback()
                    && !ip.is_multicast(),
                "客户端虚拟 IP 无效、重复或为网段地址"
            );
            groups(&c.groups, &declared)?;
        }
        Ok(())
    }
    pub fn ports(&self, ports: &mut BTreeSet<(bool, u16)>) -> Result<()> {
        ensure!(self.forwards.len() <= 16, "最多 16 条端口转发");
        for f in &self.forwards {
            let a = addr(&f.bind_addr)?;
            let to = addr(&f.dst_addr)?;
            ensure!(
                matches!(f.proto.as_str(), "tcp" | "udp")
                    && a.ip() == Ipv4Addr::LOCALHOST
                    && a.port() >= 1024
                    && !to.ip().is_loopback()
                    && !to.ip().is_unspecified(),
                "转发仅允许绑定 127.0.0.1 的非特权端口，目标需为对端 IP 和端口"
            );
            ensure!(
                ports.insert((f.proto == "tcp", a.port())),
                "端口转发与本机其他端口冲突"
            );
        }
        if self.portal.enabled {
            ensure!(
                ports.insert((false, addr(&self.portal.wireguard_listen)?.port())),
                "WireGuard UDP 端口与其他监听冲突"
            )
        }
        Ok(())
    }
    pub fn emit(&self, v: &mut Value, export: bool) {
        let mut flags = json!(self.flags);
        let fields = flags.as_object_mut().unwrap();
        fields.retain(|_, v| !v.is_null() && v.as_u64() != Some(0));
        if self.flags.data_compress_algo.is_empty() {
            fields.remove("data_compress_algo");
        }
        v["flags"].as_object_mut().unwrap().append(fields);
        if self.secure {
            v["secure_mode"] = json!({"enabled":true})
        }
        if self.dhcpv6 {
            v["dhcpv6"] = json!(true)
        }
        if !self.mapped.trim().is_empty() {
            v["mapped_listeners"] = json!(lines(&self.mapped).collect::<Vec<_>>())
        }
        if !self.forwards.is_empty() {
            v["port_forward"] = json!(self.forwards)
        }
        if !self.dns.domain.is_empty() || !self.dns.zone.is_empty() {
            v["dns"] = json!(self.dns);
            if self.dns.domain.is_empty() {
                v["dns"].as_object_mut().unwrap().remove("domain");
            }
        }
        if self.portal.enabled || export && !self.portal.wireguard_listen.is_empty() {
            v["vpn_portal_config"] = json!(self.portal);
            if self.portal.wireguard_private_key.is_empty() {
                v["vpn_portal_config"]
                    .as_object_mut()
                    .unwrap()
                    .remove("wireguard_private_key");
            }
        }
        if !self.acl.chains.is_empty() || !self.acl.group.declares.is_empty() {
            v["acl"] = json!({"acl_v1":self.acl})
        }
    }
}
pub fn clean(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|_, v| !v.is_null());
            for v in m.values_mut() {
                clean(v)
            }
        }
        Value::Array(a) => {
            for x in a {
                clean(x)
            }
        }
        _ => (),
    }
}
impl Portal {
    fn key(&self) -> Result<[u8; 32]> {
        let key: [u8; 32] = STANDARD
            .decode(&self.wireguard_private_key)
            .ok()
            .and_then(|v| v.try_into().ok())
            .ok_or_else(|| anyhow!("WireGuard 需要 Base64 编码的 32 字节私钥"))?;
        ensure!(key != [0; 32], "WireGuard 私钥无效");
        Ok(key)
    }
    pub fn conf(&self, name: &str, endpoint: &str, extra: &str) -> Result<String> {
        ensure!(self.enabled, "请先保存并启用门户");
        let c = self
            .clients
            .iter()
            .find(|c| c.name == name)
            .context("找不到已保存的客户端")?;
        let url = endpoint.parse::<SocketAddr>().ok();
        let domain_ok = endpoint
            .rsplit_once(':')
            .is_some_and(|(d, p)| domain(d) && p.parse::<u16>().unwrap_or(0) > 0);
        ensure!(
            url.is_some_and(|a| !a.ip().is_unspecified() && a.port() > 0)
                || domain_ok && !endpoint.starts_with("0.0.0.0:"),
            "请填写客户端可达的门户地址和端口"
        );
        let key = self.key()?;
        let public = x25519_dalek::x25519(key, x25519_dalek::X25519_BASEPOINT_BYTES);
        let mut context = vec![];
        for s in ["wireguard-client", name] {
            context.extend_from_slice(&(s.len() as u32).to_be_bytes());
            context.extend_from_slice(s.as_bytes())
        }
        let mut private = [0; 32];
        hkdf::Hkdf::<sha2::Sha256>::new(Some(b"easytier/wireguard-portal/v1"), &key)
            .expand(&context, &mut private)
            .map_err(|_| anyhow!("客户端配置生成失败"))?;
        let (net, _) = cidr(&c.virtual_ip)?;
        let (ip, prefix) = c.virtual_ip.split_once('/').unwrap();
        let mut allowed = BTreeSet::from([format!("{}/{prefix}", Ipv4Addr::from(net))]);
        for s in lines(extra) {
            ensure!(acl_ip(s) && s.contains('/'), "额外路由请使用规范 CIDR");
            allowed.insert(s.into());
        }
        Ok(format!("[Interface]\nPrivateKey = {}\nAddress = {ip}/32\n\n[Peer]\nPublicKey = {}\nAllowedIPs = {}\nEndpoint = {endpoint}\nPersistentKeepalive = 25\n",STANDARD.encode(private),STANDARD.encode(public),allowed.into_iter().collect::<Vec<_>>().join(", ")))
    }
}

model!(Identity {
    network_name: String,
    network_secret: String
});
model!(Peer { uri: String });
model!(Subnet { cidr: String });
model!(AclDocument { acl_v1: Acl });
model!(Secure { enabled: bool });
model!(Document{
 instance_name:String,hostname:String,dhcp:Option<bool>,ipv4:String,dhcpv6:bool,
 network_identity:Identity,peer:Vec<Peer>,listeners:Vec<String>,mapped_listeners:Vec<String>,
 proxy_network:Vec<Subnet>,routes:Option<Vec<String>>,socks5_proxy:String,
 port_forward:Vec<Forward>,exit_nodes:Vec<String>,dns:Dns,acl:AclDocument,
 secure_mode:Secure,flags:std::collections::BTreeMap<String,Value>,vpn_portal_config:Option<Portal>
});
pub fn import(text: &str) -> Result<Profile> {
    ensure!(text.len() <= 65536, "TOML 超过 64 KiB");
    let mut doc: toml::Value =
        toml::from_str(text).map_err(|_| anyhow!("TOML 语法错误，请检查引号、数组和重复字段"))?;
    if let Some(w) = doc
        .get_mut("vpn_portal_config")
        .and_then(|x| x.as_table_mut())
    {
        w.entry("enabled").or_insert(toml::Value::Boolean(true));
    }
    let d: Document = doc.try_into().map_err(|e: toml::de::Error| {
        let m = e.message();
        if m.starts_with("unknown field") {
            anyhow!(
                "不支持的配置项 {}",
                m.split(',')
                    .next()
                    .unwrap_or("")
                    .trim_start_matches("unknown field ")
            )
        } else {
            anyhow!("配置项类型有误，请检查 TOML 字段")
        }
    })?;
    let mut f = d.flags;
    macro_rules! take {
        ($key:literal,$fallback:expr) => {
            match f.remove($key) {
                Some(x) => {
                    serde_json::from_value::<_>(x).context(concat!("字段类型错误 ", $key))?
                }
                None => $fallback,
            }
        };
    }
    let encrypt: bool = take!("enable_encryption", true);
    ensure!(encrypt, "不支持禁用传输加密");
    let threads = take!("multi_thread_count", 2u8);
    let multi: bool = take!("multi_thread", true);
    let socks = if d.socks5_proxy.is_empty() {
        0
    } else {
        let p = d
            .socks5_proxy
            .trim_end_matches('/')
            .strip_prefix("socks5://127.0.0.1:")
            .context("仅支持本机回环 SOCKS5")?;
        p.parse().context("代理端口无效")?
    };
    if let Some(dhcp) = d.dhcp {
        ensure!(dhcp == d.ipv4.is_empty(), "DHCP 与 IPv4 地址设置冲突")
    }
    let mut p = Profile {
        name: if d.instance_name.is_empty() {
            d.network_identity.network_name.clone()
        } else {
            d.instance_name
        },
        host: if d.hostname.is_empty() {
            "android".into()
        } else {
            d.hostname
        },
        network: d.network_identity.network_name,
        secret: d.network_identity.network_secret,
        ip: d.ipv4,
        peers: d
            .peer
            .into_iter()
            .map(|x| x.uri)
            .collect::<Vec<_>>()
            .join("\n"),
        listeners: d.listeners.join("\n"),
        subnets: d
            .proxy_network
            .into_iter()
            .map(|x| x.cidr)
            .collect::<Vec<_>>()
            .join("\n"),
        exits: d.exit_nodes.join("\n"),
        socks,
        mtu: take!("mtu", 1380u16),
        threads: if multi { threads } else { 1 },
        protocol: take!("default_protocol", "tcp".to_string()),
        ipv6: take!("enable_ipv6", true),
        private: take!("private_mode", false),
        latency: take!("latency_first", false),
        lazy: take!("lazy_p2p", false),
        tcp: !take!("disable_tcp_hole_punching", false),
        udp: !take!("disable_udp_hole_punching", false),
        symmetric: !take!("disable_sym_hole_punching", false),
        p2p: !take!("disable_p2p", false),
        upnp: !take!("disable_upnp", false),
        mode: "smart".into(),
        battery: 15,
        idle: 30,
        ..Profile::default()
    };
    if let Some(b) = f.remove("enable_udp_broadcast_relay") {
        ensure!(b == false, "本地 UDP 广播转发仅支持 Windows")
    }
    let flags = serde_json::from_value(json!(f)).map_err(|e| {
        anyhow!(
            "不支持的 flags 配置或字段类型错误 {}",
            if e.to_string().starts_with("unknown field") {
                e.to_string().split(',').next().unwrap_or("").to_string()
            } else {
                String::new()
            }
        )
    })?;
    p.advanced = Advanced {
        secure: d.secure_mode.enabled,
        dhcpv6: d.dhcpv6,
        manual: d.routes.is_some(),
        mapped: d.mapped_listeners.join("\n"),
        flags,
        dns: d.dns,
        forwards: d.port_forward,
        portal: d.vpn_portal_config.unwrap_or_default(),
        acl: d.acl.acl_v1,
    };
    p.routes = d.routes.unwrap_or_default().join("\n");
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> Profile {
        let mut p = import(include_str!("../tests/desktop.toml")).unwrap();
        p.id = "012345678912abcd".into();
        p.normalize(None).unwrap();
        p
    }
    #[test]
    fn round_trip_desktop() {
        let p = demo();
        let text = p.render(true).unwrap();
        assert!(!text.contains("dev_name"));
        let mut q = import(&text).unwrap();
        q.id = p.id.clone();
        q.normalize(None).unwrap();
        assert_eq!(p.toml().unwrap(), q.toml().unwrap());
        let view = p.public().to_string();
        assert!(
            !view.contains("demo-pass") && !view.contains(&p.advanced.portal.wireguard_private_key)
        );
        if std::env::var_os("ET_WRITE_FIXTURE").is_some() {
            std::fs::write("cache/roundtrip.toml", q.toml().unwrap()).unwrap();
        }
    }
    #[test]
    fn rejects_lossy_import() {
        assert!(import("rpc_portal='0.0.0.0:8888'").is_err());
        assert!(import("[flags]\nunknown_option=true").is_err());
        assert!(import("[flags]\nenable_udp_broadcast_relay=true").is_err());
    }
    #[test]
    fn upstream_portal_vector() {
        let mut p = demo().advanced.portal;
        p.wireguard_private_key = STANDARD.encode([7; 32]);
        p.clients[0].name = "laptop".into();
        let conf = p.conf("laptop", "home.example:51820", "").unwrap();
        let expected = STANDARD.encode([
            5, 98, 244, 32, 245, 111, 41, 24, 163, 149, 201, 218, 22, 228, 8, 224, 134, 16, 173,
            29, 62, 138, 202, 41, 172, 230, 189, 237, 207, 100, 51, 236,
        ]);
        assert!(conf.contains(&expected) && conf.contains("10.42.0.0/24"));
    }
    #[test]
    fn conflicting_ports_and_groups() {
        let mut p = demo();
        p.advanced.portal.wireguard_listen = "0.0.0.0:11010".into();
        assert!(p.ports().is_err());
        let mut p = demo();
        p.advanced.acl.group.members.push("unknown".into());
        assert!(p.normalize(None).is_err());
    }
}
