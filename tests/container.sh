#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p cache
python3 -c 'import json; print(json.dumps(dict(op="import",text=open("tests/desktop.toml").read())))' >cache/import.json
version=$(sed -n 's/^version=v//p' module/module.prop)
COPYFILE_DISABLE=1 tar -cf - "dist/EasyTier-Mobile-$version-arm64.zip" tests/android.sh cache/import.json |
  docker run --rm -i --network=none --tmpfs /data:exec,size=96m --tmpfs /tmp:size=48m --cap-drop=ALL --cap-add=NET_ADMIN --device=/dev/net/tun --security-opt=no-new-privileges alpine:3.22 sh -ec '
    cd /tmp
    tar xf -
    mv cache/import.json /tmp/import.json
    mv dist/*.zip /tmp/module.zip
    MOBILE_TEST_SANDBOX=isolated sh tests/android.sh
  '
