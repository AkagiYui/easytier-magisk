#!/bin/sh
# Run only in an isolated disposable Linux container with its own network namespace.
set -eu
[ "$MOBILE_TEST_SANDBOX" = "isolated" ] && [ ! -e /data/adb ] && [ ! -e /system ] || exit 2
mkdir -p /system/bin /data/adb/modules/easytier_mobile
cd /data/adb/modules/easytier_mobile
unzip -qo /tmp/module.zip
grep -Fxq 'name=EasyTier Magisk Module' module.prop
grep -Fxq 'id=easytier_mobile' module.prop
export PATH=/system/bin:$PATH
printf '#!/bin/sh\necho 1\n' >/system/bin/getprop
printf '#!/bin/sh\necho "  mWakefulness=Asleep"\n' >/system/bin/dumpsys
chmod +x /system/bin/getprop /system/bin/dumpsys
ln -s "$(command -v ip)" /system/bin/ip
MODPATH=$PWD
ARCH=arm64 API=33
abort(){ echo "$*";exit 2; }
ui_print(){ echo "$*"; }
set_perm(){ chmod "$4" "$1"; }
. ./customize.sh
m=./bin/easytier-manager
c=./bin/easytier-core
$c --version
# Emulate the database persisted by 0.1.0 without any 'advanced' fields.
mkdir -p /data/adb/easytier_mobile
chmod 700 /data/adb/easytier_mobile
cat >/data/adb/easytier_mobile/profiles.json <<'LEGACY'
[{"id":"0000000000000011","name":"legacy","host":"android","network":"old-mesh","secret":"demo-legacy","ip":"10.20.9.1/24","peers":"udp://127.0.0.1:21019","routes":"192.168.93.0/24","protocol":"udp","udp":true,"p2p":true,"mtu":1380,"threads":1,"mode":"manual","idle":30,"battery":20,"wifi":true}]
LEGACY
chmod 600 /data/adb/easytier_mobile/profiles.json
sh "$PWD/service.sh"
sleep 1
call(){ "$m" call "$(printf '%s' "$1"|base64|tr -d '\n')"; }
legacy=$($m list)
echo "$legacy" | grep -q '"manual":true'
echo "$legacy" | grep -q '"battery":20'
echo "$legacy" | grep -q '"mode":"manual"'
echo "$legacy" | grep -q '"wifi":true'
if echo "$legacy" | grep -q 'demo-legacy'; then exit 1; fi
call '{"op":"delete","id":"0000000000000011"}' >/dev/null
# Use the exact manager and core from the ZIP to import and re-export the fixture.
draft=$(call "$(cat /tmp/import.json)" | sed 's/^{"draft"://;s/}$//')
echo "$draft" | grep -q '"mode":"smart"'
echo "$draft" | grep -q '"battery":15'
res=$(call '{"op":"save","profile":'"$draft"'}')
aid=$(echo "$res" | grep -o '"id":"[a-f0-9]*"'|head -1 |cut -d'"' -f4)
[ -n "$aid" ] || { echo "failed to save sample"; exit 1; }
if echo "$res" | grep -q 'demo-pass'; then exit 1; fi
call '{"op":"export","confirmed":true,"id":"'$aid'"}' | grep -q 'wireguard_private_key'
call '{"op":"wireguard","confirmed":true,"id":"'$aid'","client":"tablet","endpoint":"vpn.example:51820"}' | grep -q 'Address = 10.42.0.21/32'
call '{"op":"start","id":"'$aid'"}' >/dev/null
sleep 4
$m list | grep -Fq '10.42.0.8' || { echo 'no advanced TUN'; $m list|grep -o '"events":.*"ips":' |cut -c1-180; exit 1; }
grep -iq ':CA6C ' /proc/net/udp /proc/net/udp6 || { echo 'missing WireGuard listener'; exit 1; }
grep -iq ':20FB ' /proc/net/tcp || { echo 'missing TCP forward'; exit 1; }
echo 'Advanced TUN, WireGuard and TCP forward listeners OK'
call '{"op":"stop","id":"'$aid'"}' >/dev/null
call '{"op":"delete","id":"'$aid'"}' >/dev/null
echo 'Upgrade + ARM64 advanced import and export OK'
for n in 1 2;do
 mode=smart
 [ "$n" = 1 ] || mode=daily
 out=$(call '{"op":"save","profile":{"name":"home'$n'","host":"android","network":"home'$n'","secret":"sampleTest","ip":"10.107.'$n'.1/24","peers":"udp://127.0.0.1:33900","listeners":"udp://0.0.0.0:1101'$n'","mtu":1380,"protocol":"udp","threads":1,"ipv6":true,"lazy":true,"tcp":true,"udp":true,"p2p":true,"mode":"'$mode'","boot":true,"battery":0,"idle":30}}')
 echo "$out"|grep -q '"error"' && { echo "$out";exit 1; }
 id=$(echo "$out"|grep -o '"id":"[a-f0-9]*"'|tail -1|cut -d'"' -f4)
 [ -n "$id" ]
 [ "$n" = 2 ] || first=$id
 call '{"op":"start","id":"'$id'"}' >/dev/null
done
sleep 3
ip -4 addr show|grep 'inet '
ip -4 rule show
check(){ output=$($m list); echo "$output" |grep -q 'sampleTest' && exit 1; echo "$output"|grep -o '"ips":\[[^]]*\]\|"peers":\[[^]]*\]\|"issue":"[^"]*"' ; echo "$output"|grep -Fq "$1" || { echo "$output";exit 1; }; }
check '10.107.1.1'
check '10.107.2.1'
# Missing Android power state must not break either network.
printf '#!/bin/sh\nexit 1\n' >/system/bin/dumpsys
# Initial kernel traffic (e.g. IPv6 discovery) can advance TUN counters.
# The manager deliberately skips screen probes on a busy sample.
for attempt in 1 2 3 4 5; do
  state=$(call '{"op":"start","id":"'$first'"}')
  echo "$state" | grep -q "无法识别屏幕状态" && break
  sleep 0.2
done
echo "$state" | grep -q "无法识别屏幕状态"
printf '#!/bin/sh\necho "  mWakefulness=Awake"\n' >/system/bin/dumpsys
call '{"op":"start","id":"'$first'"}' | grep -q '"issue":""'
check '10.107.1.1'
check '10.107.2.1'
# A third mobile core joins home1 on loopback only. No non-local links exist.
cat >/tmp/peer.toml <<'EOF'
hostname="nas"
ipv4="10.107.1.2/24"
dhcp=false
listeners=[]
[[peer]]
uri="udp://127.0.0.1:11011"
[network_identity]
network_name="home1"
network_secret="sampleTest"
[flags]
no_tun=true
p2p_only=true
lazy_p2p=false
disable_upnp=true
EOF
mkfifo /tmp/power
ETM_POWER_PIPE=1 $c -c /tmp/peer.toml --rpc-portal 127.0.0.1:30133 </tmp/power >/tmp/peer.log 2>&1 &
other=$!
exec 3>/tmp/power
sleep 4
check '10.107.1.1'
$m list | grep -Eq '"peers":\["[0-9]+'
grep -E "peer added|error|ERROR" /tmp/peer.log|head -4
# Advance only the supervisor samples. The shipping binary uses the same pipe.
printf '100\n399\n' >&3
sleep 1
if grep -q '^ETM_POWER' /tmp/peer.log; then exit 1; fi
printf '400\n999\n1000\n' >&3
sleep 1
test "$(grep '^ETM_POWER' /tmp/peer.log|cut -c11|tr -d '\n')" = "12"
# Send a real data packet via the local TUN. Peer has no TUN so no response expected.
nc -w 1 10.107.1.2 31415 </dev/null || :
sleep 1
grep -q '^ETM_POWER 0' /tmp/peer.log || { tail -8 /tmp/peer.log; exit 1; }
printf '1100\n1400\n2000\n0\n' >&3
sleep 1
grep '^ETM_POWER' /tmp/peer.log
test "$(grep '^ETM_POWER' /tmp/peer.log|cut -c11|tr -d '\n')" = "120120"
kill -0 "$other"
$m list | grep -q '"wake":false'
echo "ARM64 smart power: 5/15 min, payload recovery, screen/charging reset OK"
kill "$other" || :
call '{"op":"restart","id":"'$first'"}' >/dev/null
sleep 2
check '10.107.2.1'
call '{"op":"stop","id":"'$first'"}' >/dev/null
check '10.107.2.1'
ip -4 rule show
$m shutdown;echo;sleep 2
sh "$PWD/service.sh";sleep 3
check '10.107.1.1'
check '10.107.2.1'
touch disable;sleep 3
test ! -S /data/adb/easytier_mobile/manager.sock
if ip -4 rule show | grep -q '^17863:'; then exit 1; fi
echo 'ZIP integration OK'
