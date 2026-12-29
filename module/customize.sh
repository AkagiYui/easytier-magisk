#!/system/bin/sh
[ "$ARCH" = arm64 ] || abort "EasyTier Magisk Module 需要 ARM64"
[ "$API" -ge 28 ] || abort "需要 Android 9 或更高版本"
ui_print "- EasyTier Magisk Module · 0.3.0"
for name in easytier-manager easytier-core; do
  [ -f "$MODPATH/bin/$name" ] || abort "缺少 $name"
  set_perm "$MODPATH/bin/$name" 0 0 0755
done
for name in action.sh service.sh uninstall.sh; do
  set_perm "$MODPATH/$name" 0 0 0755
done
[ -f "$MODPATH/webroot/index.html" ] || abort "缺少 WebUI"
ui_print "- 安装后重启，在支持模块 WebUI 的管理器中打开。"
ui_print "- 初次安装不自动联网。请避免与旧 EasyTier 模块同时运行。"
