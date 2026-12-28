import { useState } from "preact/hooks";
import type { ComponentChildren } from "preact";

const flags = () => ({
  p2p_only: false,
  need_p2p: false,
  disable_relay_data: false,
  relay_all_peer_rpc: false,
  enable_udp_fec: false,
  enable_udp_fec_kcp: false,
  enable_udp_fec_quic: false,
  enable_kcp_proxy: false,
  enable_quic_proxy: false,
  disable_kcp_input: false,
  disable_quic_input: false,
  use_smoltcp: false,
  proxy_forward_by_system: false,
  accept_dns: false,
  enable_exit_node: false,
  relay_network_whitelist: "",
  data_compress_algo: "",
  bind_device: null as boolean | null,
  foreign_relay_bps_limit: 0,
  instance_recv_bps_limit: 0,
});
const record = () => ({
  name: "",
  type: "A",
  value: "",
  ttl: null as number | null,
});
const zone = () => ({
  origin: "",
  ttl: null as number | null,
  records: [record()],
});
const client = () => ({ name: "", virtual_ip: "", groups: [] as string[] });
const group = () => ({ group_name: "", group_secret: "" });
const rule = () => ({
  name: "",
  description: "",
  enabled: true,
  stateful: true,
  protocol: 5,
  action: 1,
  priority: 100,
  source_ips: [] as string[],
  destination_ips: [] as string[],
  ports: [] as string[],
  source_ports: [] as string[],
  source_groups: [] as string[],
  destination_groups: [] as string[],
  rate_limit: 0,
  burst_limit: 0,
});
const chain = () => ({
  name: "",
  chain_type: 1,
  description: "",
  enabled: true,
  default_action: 0,
  rules: [] as ReturnType<typeof rule>[],
});
const forward = () => ({
  proto: "tcp",
  bind_addr: "127.0.0.1:",
  dst_addr: "",
  comment: "",
});
const list = <T,>(_: () => T): T[] => [];
export const advanced = () => ({
  secure: false,
  dhcpv6: false,
  manual: false,
  mapped: "",
  flags: flags(),
  dns: { domain: "", zone: list(zone) },
  forwards: list(forward),
  portal: {
    enabled: false,
    wireguard_listen: "",
    wireguard_private_key: "",
    clients: list(client),
  },
  acl: {
    group: { declares: list(group), members: [] as string[] },
    chains: list(chain),
  },
});
type Advanced = ReturnType<typeof advanced>;
type Props = {
  a: Advanced;
  update: (a: Advanced) => void;
  tab: string;
  canExport: boolean;
  io: <T>(v: unknown) => Promise<T>;
  id: string;
};
export function Text({
  name,
  value,
  hint = "",
  on,
  kind = "text",
  rows = 3,
}: {
  name: string;
  value: string;
  hint?: string;
  on: (s: string) => void;
  kind?: string;
  rows?: number;
}) {
  const attr = {
    value,
    placeholder: hint,
    spellcheck: false,
    autoComplete: "off",
    onInput: (e: Event) => on((e.target as HTMLInputElement).value),
  };
  return (
    <label class="field">
      {name}
      {kind === "multi" ? (
        <textarea {...attr} rows={rows} />
      ) : (
        <input type={kind} {...attr} />
      )}
    </label>
  );
}
export function Toggle({
  name,
  value,
  on,
  hint,
}: {
  name: string;
  value: boolean;
  on: (v: boolean) => void;
  hint?: string;
}) {
  return (
    <label class="row">
      <span>
        {name}
        {hint && <small>{hint}</small>}
      </span>
      <input
        type="checkbox"
        checked={value}
        onChange={(e) => on(e.currentTarget.checked)}
      />
    </label>
  );
}
function Choice({
  name,
  value,
  options,
  on,
}: {
  name: string;
  value: string;
  options: string[];
  on: (s: string) => void;
}) {
  return (
    <label class="row">
      {name}
      <select value={value} onChange={(e) => on(e.currentTarget.value)}>
        {options.map((s) => (
          <option value={s}>{s}</option>
        ))}
      </select>
    </label>
  );
}
function Tokens({
  name,
  value,
  on,
  hint = "多个值用逗号分隔",
}: {
  name: string;
  value: string[];
  on: (v: string[]) => void;
  hint?: string;
}) {
  const [draft, set] = useState(value.join(", "));
  return (
    <Text
      name={name}
      value={draft}
      hint={hint}
      on={(s) => {
        set(s);
        on(s.split(/[,，\s]+/).filter(Boolean));
      }}
    />
  );
}
function Repeat<T>({
  name,
  items,
  add,
  fields,
  update,
  max = 64,
}: {
  name: string;
  items: T[];
  add: () => T;
  fields: (
    item: T,
    update: (v: Partial<T>) => void,
    i: number,
  ) => ComponentChildren;
  update: (v: T[]) => void;
  max?: number;
}) {
  const [rev, bump] = useState(0);
  return (
    <div class="repeat">
      {items.map((item, i) => (
        <div key={rev + "-" + i} class="nested">
          <div class="row subhead">
            <strong>
              {name} {i + 1}
            </strong>
            <button
              class="delete"
              onClick={() => {
                bump(rev + 1);
                update(items.filter((_, j) => i !== j));
              }}
            >
              移除
            </button>
          </div>
          {fields(
            item,
            (v) =>
              update(items.map((it, j) => (i === j ? { ...it, ...v } : it))),
            i,
          )}
        </div>
      ))}
      {items.length < max && (
        <button class="add" onClick={() => update([...items, add()])}>
          ＋ 添加{name}
        </button>
      )}
    </div>
  );
}
export function Options({ a, update, tab, canExport, io, id }: Props) {
  const f = a.flags,
    d = a.dns,
    w = a.portal,
    acl = a.acl;
  const [clientName, choose] = useState(""),
    [endpoint, setEndpoint] = useState(""),
    [extra, setExtra] = useState("");
  function flag(k: keyof typeof f, name: string, hint = "") {
    return (
      <Toggle
        name={name}
        value={!!f[k]}
        hint={hint}
        on={(v) => update({ ...a, flags: { ...f, [k]: v } })}
      />
    );
  }
  function patch(b: Partial<typeof f>) {
    update({ ...a, flags: { ...f, ...b } });
  }
  const tt = (t: number | null) => (t === null ? "" : String(t));
  const action = ["跳过", "允许", "丢弃"],
    directions = ["入站", "出站", "转发"],
    protos = ["TCP", "UDP", "ICMP", "ICMPv6", "任意"];
  if (tab === "transport")
    return (
      <>
        <article>
          <Choice
            name="数据压缩"
            value={f.data_compress_algo || "None"}
            options={["None", "Zstd", "Lzo"]}
            on={(v) => patch({ data_compress_algo: v })}
          />
          <Choice
            name="流量代理"
            value={
              f.enable_kcp_proxy ? "KCP" : f.enable_quic_proxy ? "QUIC" : "关闭"
            }
            options={["关闭", "QUIC", "KCP"]}
            on={(v) =>
              patch({
                enable_kcp_proxy: v === "KCP",
                enable_quic_proxy: v === "QUIC",
              })
            }
          />
          {flag("disable_kcp_input", "禁止 KCP 入站")}
          {flag("disable_quic_input", "禁止 QUIC 入站")}
        </article>
        <h2>前向纠错</h2>
        <article>
          {flag("enable_udp_fec", "UDP 纠错")}
          {flag("enable_udp_fec_kcp", "KCP 纠错")}
          {flag("enable_udp_fec_quic", "QUIC 纠错")}
          <p>
            双方需要支持对应功能。纠错会增加流量和耗电，建议仅在丢包明显时开启。
          </p>
        </article>
      </>
    );
  if (tab === "relay")
    return (
      <>
        <article>
          {flag("disable_relay_data", "禁止中转数据")}
          {flag(
            "relay_all_peer_rpc",
            "允许转发全部节点的 RPC",
            "允许白名单外的网络交换连接协商信息。",
          )}
          <Text
            name="中转网络白名单"
            value={f.relay_network_whitelist}
            hint="空格分隔，支持 * 和 ?"
            on={(v) => patch({ relay_network_whitelist: v })}
          />
          <p>留空不为其他网络中转，星号匹配所有网络。</p>
        </article>
        <h2>带宽限制</h2>
        <article>
          {(
            ["instance_recv_bps_limit", "foreign_relay_bps_limit"] as const
          ).map((k, i) => (
            <Text
              name={i ? "其他网络中转上限" : "本网络接收上限"}
              value={String(f[k])}
              kind="number"
              on={(s) => patch({ [k]: Number(s) })}
            />
          ))}
          <p>单位为字节/秒，填 0 使用核心默认值。</p>
        </article>
      </>
    );
  if (tab === "forwards")
    return (
      <>
        <p>仅绑定本机回环地址。目标为虚拟网络中另一台设备的 IP 和端口。</p>
        <Repeat
          name="转发规则"
          max={16}
          items={a.forwards}
          add={forward}
          update={(forwards) => update({ ...a, forwards })}
          fields={(r, set) => (
            <>
              <Text
                name="备注"
                value={r.comment}
                on={(comment) => set({ comment })}
                hint="例如 家庭 NAS"
              />
              <Choice
                name="协议"
                value={r.proto}
                options={["tcp", "udp"]}
                on={(proto) => set({ proto })}
              />
              <Text
                name="本机监听"
                hint="127.0.0.1:8443"
                value={r.bind_addr}
                on={(bind_addr) => set({ bind_addr })}
              />
              <Text
                name="转发目标"
                hint="10.42.0.2:443"
                value={r.dst_addr}
                on={(dst_addr) => set({ dst_addr })}
              />
            </>
          )}
        />
      </>
    );
  if (tab === "dns")
    return (
      <>
        <article>
          {flag(
            "accept_dns",
            "启用 Magic DNS",
            "由核心请求接管域名解析，系统是否采用取决于 Android 网络环境。",
          )}
          <Text
            name="网络域名"
            value={d.domain}
            hint="et.net"
            on={(domain) => update({ ...a, dns: { ...d, domain } })}
          />
        </article>
        <h2>自定义解析</h2>
        <Repeat
          name="区域"
          items={d.zone}
          add={zone}
          update={(zone) => update({ ...a, dns: { ...d, zone } })}
          fields={(z, set) => (
            <>
              <div class="duo">
                <Text
                  name="区域域名"
                  value={z.origin}
                  hint="lan.example"
                  on={(origin) => set({ origin })}
                />
                <Text
                  name="TTL（秒）"
                  kind="number"
                  hint="默认"
                  value={tt(z.ttl)}
                  on={(s) => set({ ttl: s === "" ? null : +s })}
                />
              </div>
              <Repeat
                name="记录"
                items={z.records}
                add={record}
                update={(records) => set({ records })}
                fields={(r, edit) => (
                  <>
                    <Choice
                      name="记录类型"
                      value={r.type}
                      options={"A AAAA CNAME MX NS TXT SRV PTR SOA HINFO NAPTR CERT SSHFP TLSA CSYNC SVCB HTTPS OPENPGPKEY CAA ANAME".split(
                        " ",
                      )}
                      on={(type) => edit({ type })}
                    />
                    <div class="duo">
                      <Text
                        name="主机记录"
                        hint="nas 或 @"
                        value={r.name}
                        on={(name) => edit({ name })}
                      />
                      <Text
                        name="TTL（秒）"
                        kind="number"
                        hint="继承区域"
                        value={tt(r.ttl)}
                        on={(s) => edit({ ttl: s === "" ? null : +s })}
                      />
                    </div>
                    <Text
                      name="记录值"
                      hint="10.42.0.2"
                      value={r.value}
                      on={(value) => edit({ value })}
                    />
                  </>
                )}
              />
            </>
          )}
        />
      </>
    );
  if (tab === "portal")
    return (
      <>
        <article>
          <Toggle
            name="启用 WireGuard 门户"
            value={w.enabled}
            on={(enabled) =>
              update({
                ...a,
                portal: {
                  ...w,
                  enabled,
                  wireguard_listen: w.wireguard_listen || "0.0.0.0:51820",
                },
              })
            }
          />
          <Text
            name="UDP 监听地址"
            hint="0.0.0.0:51820"
            value={w.wireguard_listen}
            on={(wireguard_listen) =>
              update({ ...a, portal: { ...w, wireguard_listen } })
            }
          />
          <Text
            name="门户私钥"
            kind="password"
            hint="留空沿用，首次启用自动生成"
            value={w.wireguard_private_key}
            on={(wireguard_private_key) =>
              update({ ...a, portal: { ...w, wireguard_private_key } })
            }
          />
        </article>
        <h2>接入设备</h2>
        <Repeat
          name="客户端"
          items={w.clients}
          add={client}
          update={(clients) => update({ ...a, portal: { ...w, clients } })}
          fields={(c, set) => (
            <>
              <Text
                name="客户端名称"
                value={c.name}
                on={(name) => set({ name })}
                hint="tablet"
              />
              <Text
                name="虚拟 IPv4 与前缀"
                value={c.virtual_ip}
                on={(virtual_ip) => set({ virtual_ip })}
                hint="10.42.0.21/24"
              />
              <Tokens
                name="所属 ACL 组"
                value={c.groups}
                on={(groups) => set({ groups })}
              />
              {canExport && w.enabled && (
                <button class="add" onClick={() => choose(c.name)}>
                  导出 .conf
                </button>
              )}
            </>
          )}
        />
        {(!canExport || !w.enabled) && (
          <p>启用门户并保存，重新编辑即可导出客户端文件。</p>
        )}
        {clientName && (
          <Transfer
            close={() => choose("")}
            name={clientName + ".conf"}
            run={() =>
              io<{ text: string }>({
                op: "wireguard",
                id,
                confirmed: true,
                endpoint,
                client: clientName,
                routes: extra,
              })
            }
          >
            <Text
              name="客户端可达地址"
              value={endpoint}
              on={setEndpoint}
              hint="vpn.example:51820"
            />
            <Text
              kind="multi"
              name="额外 AllowedIPs · 每行一个"
              value={extra}
              on={setExtra}
              hint="默认含客户端所在的虚拟网段"
            />
          </Transfer>
        )}
      </>
    );
  if (tab === "acl")
    return (
      <>
        <article>
          <h2>身份组</h2>
          <Tokens
            name="本机加入的组"
            value={acl.group.members}
            on={(members) =>
              update({
                ...a,
                acl: { ...acl, group: { ...acl.group, members } },
              })
            }
          />
          <Repeat
            name="组"
            items={acl.group.declares}
            add={group}
            update={(declares) =>
              update({
                ...a,
                acl: { ...acl, group: { ...acl.group, declares } },
              })
            }
            fields={(g, set) => (
              <>
                <Text
                  name="组名"
                  value={g.group_name}
                  on={(group_name) => set({ group_name })}
                />
                <Text
                  name="组密钥"
                  kind="password"
                  value={g.group_secret}
                  hint="已有组留空保留"
                  on={(group_secret) => set({ group_secret })}
                />
              </>
            )}
          />
        </article>
        <h2>规则链</h2>
        <p>优先级数字越大越优先。地址、组及端口可用逗号分隔，留空匹配全部。</p>
        <Repeat
          name="规则链"
          items={acl.chains}
          add={chain}
          update={(chains) => update({ ...a, acl: { ...acl, chains } })}
          fields={(c, set) => (
            <>
              <Text name="名称" value={c.name} on={(name) => set({ name })} />
              <Text
                name="说明"
                value={c.description}
                on={(description) => set({ description })}
              />
              <Toggle
                name="启用规则链"
                value={c.enabled}
                on={(enabled) => set({ enabled })}
              />
              <Choice
                name="流量方向"
                value={directions[c.chain_type - 1]}
                options={directions}
                on={(v) => set({ chain_type: directions.indexOf(v) + 1 })}
              />
              <Choice
                name="未命中时"
                value={action[c.default_action]}
                options={action}
                on={(v) => set({ default_action: action.indexOf(v) })}
              />
              <Repeat
                name="规则"
                items={c.rules}
                add={rule}
                update={(rules) => set({ rules })}
                fields={(r, edit) => (
                  <>
                    <div class="duo">
                      <Text
                        name="规则名称"
                        value={r.name}
                        on={(name) => edit({ name })}
                      />
                      <Text
                        name="优先级"
                        kind="number"
                        value={String(r.priority)}
                        on={(v) => edit({ priority: +v })}
                      />
                    </div>
                    <Toggle
                      name="启用规则"
                      value={r.enabled}
                      on={(enabled) => edit({ enabled })}
                    />
                    <Choice
                      name="协议"
                      value={protos[r.protocol - 1]}
                      options={protos}
                      on={(s) => edit({ protocol: protos.indexOf(s) + 1 })}
                    />
                    <Choice
                      name="命中动作"
                      value={action[r.action]}
                      options={action}
                      on={(s) => edit({ action: action.indexOf(s) })}
                    />
                    {(
                      [
                        "source_ips",
                        "destination_ips",
                        "source_ports",
                        "ports",
                        "source_groups",
                        "destination_groups",
                      ] as const
                    ).map((k, i) => (
                      <Tokens
                        name={
                          [
                            "源 IP 或网段",
                            "目标 IP 或网段",
                            "源端口",
                            "目标端口",
                            "源组",
                            "目标组",
                          ][i]
                        }
                        hint={i === 2 || i === 3 ? "443, 8000-8080" : "任意"}
                        value={r[k]}
                        on={(v) => edit({ [k]: v })}
                      />
                    ))}
                    <Toggle
                      name="连接跟踪"
                      value={r.stateful}
                      on={(stateful) => edit({ stateful })}
                    />
                    <div class="duo">
                      <Text
                        name="限速（包/秒）"
                        kind="number"
                        value={String(r.rate_limit)}
                        on={(s) => edit({ rate_limit: +s })}
                      />
                      <Text
                        name="突发量"
                        kind="number"
                        value={String(r.burst_limit)}
                        on={(s) => edit({ burst_limit: +s })}
                      />
                    </div>
                    <Text
                      name="说明"
                      value={r.description}
                      on={(description) => edit({ description })}
                    />
                  </>
                )}
              />
            </>
          )}
        />
      </>
    );
  return null;
}
export function Transfer({
  name,
  run,
  close,
  children,
}: {
  name: string;
  run: () => Promise<{ text: string }>;
  close: () => void;
  children?: ComponentChildren;
}) {
  const [text, set] = useState(""),
    [error, err] = useState(""),
    [busy, lock] = useState(false);
  return (
    <div class="modal">
      <article>
        <h2>{name}</h2>
        <p class="risk">
          导出内容含明文密钥，请仅保存到可信位置。复制后请清空剪贴板。
        </p>
        {error && <p class="risk">{error}</p>}
        {text ? (
          <>
            <textarea
              readOnly
              class="code"
              rows={10}
              aria-label="导出内容"
              value={text}
              onFocus={(e) => e.currentTarget.select()}
            />
            <a
              class="add"
              href={"data:text/plain;charset=utf-8," + encodeURIComponent(text)}
              download={name}
            >
              保存文件
            </a>
            <p>宿主不支持下载时，请长按文本全选复制。</p>
          </>
        ) : (
          children
        )}
        <div class="actions">
          <button onClick={close}>关闭</button>
          {!text && (
            <button
              class="primary"
              disabled={busy}
              onClick={async () => {
                lock(true);
                try {
                  set((await run()).text);
                  err("");
                } catch (e) {
                  err((e as Error).message);
                } finally {
                  lock(false);
                }
              }}
            >
              确认导出
            </button>
          )}
        </div>
      </article>
    </div>
  );
}
