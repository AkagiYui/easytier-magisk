# EasyTier Mobile

面向 Android 的非官方 [EasyTier](https://github.com/EasyTier/EasyTier) 模块，支持 Magisk 和 KernelSU。可同时连接多个网络，查看虚拟 IP、在线对端和收发流量，并为每个网络单独设置省电策略。

> [!IMPORTANT]
> 本项目在 EasyTier 上游源码的基础上加入了[移动端省电补丁](core/)，因此内置核心与官方原版有所不同。

## 下载与安装

适用于 **Android 9 及以上的 ARM64 设备**。

1. 登录 GitHub，打开 [GitHub Actions](https://github.com/AkagiYui/easytier-magisk/actions/workflows/build.yml) 中最近一次成功的构建，从 **Artifacts** 下载 `easytier-magisk-arm64`。解压外层归档，取出模块 ZIP 和 SHA-256 校验文件。
2. 用 Magisk 或 KernelSU 安装其中的 `EasyTier-Mobile-*-arm64.zip`，按提示重启。升级时直接覆盖安装，卸载会清除配置。

## 界面预览

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/screenshots/overview-dark.png">
    <img width="32%" src=".github/screenshots/overview-light.png" alt="连接概览，家庭内网和工作室同时运行，共有五个在线对端">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/screenshots/editor-dark.png">
    <img width="32%" src=".github/screenshots/editor-light.png" alt="编辑网络，设置节点、监听地址、打洞协议和子网路由">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/screenshots/power-dark.png">
    <img width="32%" src=".github/screenshots/power-light.png" alt="省电策略，设置智能省电、开机自动连接和低电量暂停">
  </picture>
</p>

## 连接第一个网络

1. 在 KernelSU 的模块详情中打开 **WebUI**。使用 Magisk 时，可通过 MMRL 等兼容应用打开。
2. 点击 **新建配置**，选择 **本地配置**。填写网络名称、密钥和初始节点，或在 **TOML 配置** 中导入已有配置。
3. 点击 **保存配置**，再点击 **连接**。在 **概览** 中查看虚拟 IP 和在线对端。

新建网络默认启用 **智能省电**。息屏空闲时减少打洞和心跳，收到业务流量后恢复。未充电且电量不高于 15% 时会暂停网络。可在 **编辑 → 省电策略** 中调整阈值或关闭低电量暂停。
