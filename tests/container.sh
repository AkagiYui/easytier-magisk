#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p cache
python3 -c 'import json; print(json.dumps(dict(op="import",text=open("tests/desktop.toml").read())))' >cache/import.json
version=$(sed -n 's/^version=v//p' module/module.prop)
rustc --edition 2021 --target aarch64-unknown-linux-musl -C linker=rust-lld -C strip=symbols tests/phone.rs -o cache/phone
for scenario in android relay; do
  COPYFILE_DISABLE=1 tar -cf - "dist/EasyTier-Magisk-Module-$version-arm64.zip" "tests/$scenario.sh" cache/import.json cache/phone |
    docker run --rm -i --network=none --tmpfs /data:exec,size=96m --tmpfs /tmp:size=48m --cap-drop=ALL --cap-add=NET_ADMIN --device=/dev/net/tun --security-opt=no-new-privileges alpine:3.22 sh -ec '
      cd /tmp
      tar xf -
      mv cache/import.json /tmp/import.json
      mv dist/*.zip /tmp/module.zip
      MOBILE_TEST_SANDBOX=isolated timeout 100 sh tests/*.sh
    '
done
