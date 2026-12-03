# VeloDesk

开源、低延迟、跨平台（Windows + Ubuntu 22.04/24.04 + Android）的远程桌面控制软件。提供纯原生客户端（`velodesk-native`）、Tauri 桌面端（`velodesk-desktop`）与 Android 触控客户端，支持硬件加速编解码、多显示器独立窗口拆合、内置远程终端、隐私防护黑屏与自建中继（MIT License）。

仓库地址：`https://github.com/LilyCarry/VeloDesk`

## 核心特性

1. **四档智能压缩模式与自定义码率 / HDR 切换**
   - `LowLatency`（低延迟游戏）：H.264 Ultra-Low-Latency CBR（优先 `h264_nvenc` / `h264_qsv` / `h264_amf` / `libx264`），面向局域网与 Tailscale 高帧率直连。
   - `HighEfficiency`（高效压缩 HEVC）：H.265 / HEVC（优先 `hevc_nvenc` / `hevc_amf` / `hevc_qsv` / `libx265`，不兼容时自动回落 H.264），相比 H.264 在弱网/4G/5G 下节省约 40% 带宽，并支持 **HDR 10-bit (HEVC PQ)**。
   - `CrispText`（锐利文字）：H.264 High Profile + Spatial AQ，面向 IDE、终端与办公文本场景。
   - `CompatMjpeg`（兼容 MJPEG）：纯 Rust SIMD MJPEG 零外部依赖兜底模式。
   - 预设档位支持一键切换：`弱网`、`均衡`、`寝室直连`、`自定义`（偶数分辨率、`0.25–120 Mbps`、`5–240 FPS`）。

2. **低延迟传输、实时遥测 HUD 与断线重连**
   - 服务端与客户端全链路启用 `TCP_NODELAY`，避免 Nagle 算法引入输入与帧传输延迟。
   - 丢帧自动触发限流恢复 IDR 关键帧，防止 P 帧花屏。
   - 左侧可切换精简 / 详细（默认详细）的实时推流遥测面板：展示连接时长、链路类型、实际/目标 FPS（含静默降帧标记）、实际/目标码率、压缩模式与编码器、解码器引擎、`采集 / 编码 / 解码` 耗时（ms）、RTT + 抖动、丢包率、源分辨率到输出分辨率及累计流量。
   - 前端与 Android 客户端内置 WebSocket 指数退避自动重连。

3. **GitHub Releases 自动更新**
   - 接入 `LilyCarry/VeloDesk` 的 GitHub Releases（支持可选国内加速镜像前缀）。
   - `velodesk-native`：在设置页检查最新版本并一键下载对应平台产物到下载目录，或打开发布页。
   - Android 客户端：在设置页检查最新版本、显示更新日志与实时下载进度，并通过 `FileProvider` 直接拉起系统安装包管理器完成升级。

4. **多显示器标签页、独立窗口拆合与远程终端**
   - 支持按坐标拓扑选择多台显示器，支持标签页拖拽拆分为独立原生窗口或并排分屏，以及单个应用窗口隔离推流。
   - 内置跨平台远程 PTY 终端（`TermOpen` / `TermInput` / `TermResize` / `TermClose`），支持全尺寸/紧凑虚拟 PC 键盘与自定义组合键/宏栏。

5. **隐私防护中心与 Windows 系统服务模式**
   - **被控时黑屏与键鼠屏蔽**：Windows 使用 `WDA_EXCLUDEFROMCAPTURE` 黑幕与低级键鼠钩子（紧急恢复快捷键：`Ctrl+Alt+Shift+Home`）；Ubuntu 使用 X11 DPMS 与 `xinput` 并在退出时自动恢复。
   - **Windows 服务模式（Winlogon / UAC 支持）**：`velodesk-host.exe --service` 支持以 `LocalSystem` 服务运行，可在锁屏界面（Winlogon）与 UAC 提权界面持续采集桌面与注入输入。
   - 支持会话结束自动锁屏与唤醒解锁凭据管理。

## 工程结构

- `crates/velodesk-proto` — 控制信令（JSON）、`VDFR` 二进制视频帧头、压缩模式与遥测协议、键鼠映射表
- `crates/velodesk-core` — 多屏采集、FFmpeg 硬件/软件编码器探测、纯 Rust MJPEG 编码器、键鼠注入、隐私防护、配置读写
- `crates/velodesk-host` — 被控端服务库与独立守护进程（默认端口 `19770`，支持 `--service` 与中继注册）
- `crates/velodesk-relay` — 轻量级 WebSocket 信令与流媒体转发中继（默认端口 `19780`）
- `crates/velodesk-native` — 基于 `eframe` / `egui` 的轻量原生桌面客户端（内置本机被控托管与自动更新）
- `packages/client-core` — 跨桌面端与 Android 复用的 React + TypeScript 远程控制核心 UI 与 WebCodecs 解码器
- `apps/desktop` — Tauri v2 + React 19 + Vite 桌面端
- `apps/android` — Android WebView + Native Bridge（`FileProvider` APK 自更新、触控手势与本地存储）

## Windows 构建与运行

### 直接运行

```powershell
# 1. 构建前端资源
pnpm install
pnpm --dir apps/desktop build

# 2. 运行全工作区测试与编译
cargo test --workspace
cargo build --release -p velodesk-native -p velodesk-host -p velodesk-relay

# 启动轻量原生客户端（内置本机被控管理）
.\target\release\velodesk-native.exe

# 或单独运行无界面被控进程 / 自建中继
.\target\release\velodesk-host.exe --port 19770
.\target\release\velodesk-relay.exe --port 19780
```

### 安装为 Windows 系统服务（支持锁屏与 UAC 界面控制）

以管理员权限在 PowerShell 中运行：

```powershell
# 编译并注册 VeloDeskHost (LocalSystem) 服务，同时放行 TCP 19770 防火墙规则
powershell -ExecutionPolicy Bypass -File .\scripts\install-windows-service.ps1

# 卸载服务
powershell -ExecutionPolicy Bypass -File .\scripts\uninstall-windows-service.ps1
```

## Ubuntu 22.04 / 24.04 构建与运行

```bash
chmod +x scripts/install-ubuntu.sh
./scripts/install-ubuntu.sh
```

可选注册为 systemd 用户级后台服务：

```bash
mkdir -p ~/.config/systemd/user
cp scripts/velodesk-host.service ~/.config/systemd/user/
cp scripts/velodesk-relay.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now velodesk-host.service
```

## Android APK 构建

前置要求：Node.js 22+、pnpm、JDK 21 与 Android SDK（`ANDROID_HOME`）。

```powershell
# 1. 先构建前端静态包
pnpm --dir apps/desktop build

# 2. 同步 dist/ 到 apps/android/app/src/main/assets/www 并打包 Debug APK
powershell -ExecutionPolicy Bypass -File .\scripts\build-android.ps1
```

生成的 APK 位于 `apps/android/app/build/outputs/apk/debug/app-debug.apk`。发布标签 `v*` 推送到 GitHub 后，`.github/workflows/release.yml` 会自动构建 Windows x64、Ubuntu 24.04 x64 与 Android APK 并发布到 GitHub Releases。
