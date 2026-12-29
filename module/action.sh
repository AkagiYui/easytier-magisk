#!/system/bin/sh
MODDIR=${0%/*}
if [ -e "$MODDIR/disable" ] || [ -e "$MODDIR/remove" ]; then
  echo "请先启用 EasyTier Magisk Module 并重启"
  exit 1
fi
for host in com.dergoogler.mmrl.wx/.ui.activity.webui.WebUIActivity com.dergoogler.mmrl/.ui.activity.webui.WebUIActivity io.github.a13e300.ksuwebui/.WebUIActivity; do
  pm path "${host%%/*}" >/dev/null 2>&1 || continue
  case "$host" in com.dergoogler.*) key=MOD_ID ;; *) key=id ;; esac
  output=$(am start --user 0 -n "$host" -e "$key" easytier_mobile 2>&1)
  case "$output" in *Error*|*Exception*|*denied*) continue ;; *Starting*) exit 0 ;; esac
done
echo "请在 KernelSU 或兼容管理器（如 MMRL）的模块详情中打开 EasyTier Magisk Module WebUI。"
echo "原版 Magisk 没有内置 WebUI。"
