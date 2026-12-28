#!/system/bin/sh
MODDIR=${0%/*}
umask 077
[ -f "$MODDIR/disable" ] && exit 0
[ -f "$MODDIR/remove" ] && exit 0
(
  while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 5; done
  [ -e "$MODDIR/disable" ] && exit 0
  [ -e "$MODDIR/remove" ] && exit 0
  exec "$MODDIR/bin/easytier-manager" serve --boot
) </dev/null >/dev/null 2>&1 &
exit 0
