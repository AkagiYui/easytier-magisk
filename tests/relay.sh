#!/bin/sh
set -eu
[ "$MOBILE_TEST_SANDBOX" = isolated ] && [ ! -e /system ] || exit 2
cd /tmp
unzip -qo module.zip 'bin/*' -d /data
ip link set lo up
ip addr add 192.0.2.12/32 dev lo
c=/data/bin/easytier-core
cat >phone.toml <<'EOF'
hostname="phone"
ipv4="10.107.1.1/24"
dhcp=false
listeners=[]
[[peer]]
uri="udp://127.0.0.1:11011"
[network_identity]
network_name="offline-test"
network_secret="offline-sample"
[flags]
lazy_p2p=true
disable_upnp=true
disable_udp_hole_punching=true
disable_tcp_hole_punching=true
EOF
cat >client.toml <<'EOF'
hostname="client"
ipv4="10.107.1.2/24"
dhcp=false
listeners=["tcp://192.0.2.12:31012"]
mapped_listeners=["tcp://192.0.2.12:31012"]
[[peer]]
uri="udp://127.0.0.1:11011"
[network_identity]
network_name="offline-test"
network_secret="offline-sample"
[[port_forward]]
proto="tcp"
bind_addr="127.0.0.1:31415"
dst_addr="10.107.1.1:18080"
[flags]
no_tun=true
lazy_p2p=true
disable_upnp=true
disable_udp_hole_punching=true
disable_tcp_hole_punching=true
EOF
cat >hub.toml <<'EOF'
hostname="hub"
ipv4="10.107.1.3/24"
dhcp=false
listeners=["udp://127.0.0.1:11011"]
[network_identity]
network_name="offline-test"
network_secret="offline-sample"
[flags]
disable_p2p=true
no_tun=true
disable_upnp=true
EOF
$c -c hub.toml --rpc-portal 127.0.0.1:30135 >hub.log 2>&1 &
hub=$!
sleep 1
mkfifo power
ETM_POWER_PIPE=1 $c -c phone.toml --rpc-portal 127.0.0.1:30133 <power >phone.log 2>&1 &
phone=$!
exec 3>power
$c -c client.toml --rpc-portal 127.0.0.1:30134 >client.log 2>&1 &
client=$!
# Both endpoints initially connect only to the hub. No external connectivity.
trap 'grep -E "ERROR|ETM_POWER|peer added|removed" *.log | cut -c1-145 | tail -20' EXIT
sleep 7
cp cache/phone /data/phone
/data/phone &
http=$!
printf '100\n400\n1000\n' >&3
sleep 2
grep -q '^ETM_POWER 2' phone.log
for log in phone.log client.log; do
  test "$(grep -c 'peer connection added' "$log")" = 1
  grep 'peer connection added' "$log" | grep -q '127.0.0.1:11011'
done
request() {
  wget -q -T 8 -t 1 -O reply http://127.0.0.1:31415/
  test "$(cat reply)" = inbound-success
}
request
grep -q '^ETM_POWER 0' phone.log
echo 'Inbound HTTP during deep power saving and return to normal OK'
for delay in $(seq 1 20); do
  if grep 'peer connection added' phone.log | grep -q '192.0.2.12:31012'; then break; fi
  sleep 1
done
grep 'peer connection added' phone.log | grep -q '192.0.2.12:31012'
kill "$hub"
wait "$hub" || :
sleep 3
kill -0 "$phone"
kill -0 "$client"
request
wait "$http"
echo 'Direct TCP and second inbound HTTP after stopping the relay OK'
