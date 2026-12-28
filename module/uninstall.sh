#!/system/bin/sh
MODDIR=${0%/*}
"$MODDIR/bin/easytier-manager" shutdown >/dev/null 2>&1 || :
# Only delete this module's private data when explicitly uninstalled.
if [ -d /data/adb/easytier_mobile ] && [ ! -L /data/adb/easytier_mobile ]; then
  rm -rf /data/adb/easytier_mobile
fi
