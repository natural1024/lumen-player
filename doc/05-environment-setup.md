# LUMEN Player — 环境准备方案

> 本文档面向**第一次拿到本项目源码的开发者**，从零搭建可运行、可打包的开发环境。
> 涵盖：工具链安装 → mpv 精简版获取 → 依赖配置 → 运行 → 打包（含网络受限时的缓存方案）。

---

## 0. 总览：你需要准备哪些东西

| 依赖 | 用途 | 必须？ | 安装方式 |
|------|------|--------|----------|
| Node.js 22+ | 前端构建（Vite / React / TypeScript） | ✅ | 官网 / nvm |
| Rust 1.77+ | 后端（Tauri / Rust） | ✅ | rustup |
| MSVC 生成工具（VS Build Tools） | 编译 Rust 的 C 链接器 | ✅ | Visual Studio Installer |
| WebView2 Runtime | Tauri 运行时 | ✅（Win11 自带，Win10 需装） | 微软官网 |
| mpv 精简版 | 视频解码渲染内核 | ✅ | 下载或云端编译 |
| NSIS / WiX 打包工具 | 生成安装包（仅打包时需要） | ⚠️ 仅打包 | 见 §5 |

> 关键认知：**mpv 不是 npm/cargo 依赖**，它是一个独立的外部可执行文件。项目通过
> `find_mpv()` 按优先级查找它，运行时以子进程方式 spawn（见 §4）。这是本项目与
> 普通纯 Web 项目最大的不同。

---

## 1. 安装 Node.js

**版本要求：22+**（项目 `package.json` 用了 Vite 7、React 19，需要较新的 Node）。

```powershell
# 推荐用 nvm-windows 管理多版本
nvm install 22
nvm use 22
```

验证：

```powershell
node -v   # 应 >= v22
npm -v
```

---

## 2. 安装 Rust（rustup）

官网安装 rustup（会自动装稳定版 toolchain）：

```
https://rustup.rs
```

安装后验证：

```powershell
rustc --version   # 应 >= 1.77.2（项目 Cargo.toml 声明 rust-version = "1.77.2"）
cargo --version
```

> 如果已有旧版 Rust，执行 `rustup update stable` 升级。

---

## 3. 安装 MSVC 生成工具（关键 + 易踩坑）

Rust 在 Windows 上编译需要 **MSVC C++ 工具链**（link.exe 等）。这部分最容易出问题，单独说明。

### 3.1 安装 Visual Studio Build Tools

下载 **Visual Studio Build Tools 2022**：

```
https://visualstudio.microsoft.com/visual-cpp-build-tools/
```

安装时，在「工作负载」里勾选 **「使用 C++ 的桌面开发」**（Desktop development with C++）。它会自动带上：

- MSVC v143 编译器
- Windows 11 SDK（或 Windows 10 SDK）
- CMake 工具

> ⚠️ **磁盘空间坑（本项目实测踩过）**：
> 默认装到 C 盘，若 C 盘空间不足会报 `0x80070070`（磁盘空间不足）。
> 解决办法：用命令行指定安装路径到其他盘，并只装必要组件：

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools `
  --override "--installPath T:\VSBuildTools --nocache --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621 --quiet"
```

- `--installPath T:\VSBuildTools`：装到 T 盘（按需改）
- `--nocache`：不缓存安装包，省空间
- `--add VC.Tools.x86.x64`：MSVC 编译器（必需）
- `--add Windows11SDK.22621`：Windows 11 SDK（必需）

### 3.2 验证 MSVC 可用

```powershell
# 打开「Developer Command Prompt for VS 2022」，然后：
where link.exe     # 能找到 link.exe
cl                 # 能打印版本
```

或者普通终端里先运行（临时注入 MSVC 环境）：

```powershell
& "T:\VSBuildTools\Common7\Tools\VsDevCmd.bat" -arch=x64
```

---

## 4. 准备 mpv 精简版（核心依赖）

### 4.1 mpv 是什么、为什么单独准备

mpv 是项目的**播放内核**，负责视频解码 + 渲染。项目本身不含 mpv 二进制，运行时
通过 `src-tauri/src/state.rs` 里的 `find_mpv()` 查找它，优先级为：

1. **环境变量 `LUMEN_MPV_PATH`** 指向的 `mpv.exe`
2. **`%USERPROFILE%\mpv-portable\mpv.exe`**（以及该目录下一级子目录里的 `mpv.exe`）
3. 系统 PATH 里的 `mpv`

### 4.2 获取 mpv（两条路，任选其一）

**路线 A：直接用官方/现成 mpv（最快上手）**

下载 shinchiro 提供的 Windows 官方构建（含全格式解码，体积较大约 123MB）：

```
https://github.com/shinchiro/mpv-winbuild-cmake/releases
```

下载 7z 包，解压后把 `mpv.exe` + `d3dcompiler_43.dll` 放到 `%USERPROFILE%\mpv-portable\` 目录。

**路线 B：用本项目精简版（体积小，推荐正式使用）**

本仓库 `build-mpv/` 目录提供了精简构建方案，已把 mpv 从 123MB 压到 **45.3MB**：

```bash
# 产物已在工作区：mpv-minimal-output/ 下（7z 包 13.5MB）
ls mpv-minimal-output/mpv-minimal-x86_64-*/mpv.exe
```

若需要重新云端编译精简版，见 `build-mpv/cloud-build-guide.md`（GitHub Actions 一键编译）。

### 4.3 放置 mpv（三选一，让 `find_mpv()` 能命中）

**推荐方式**：解压到用户目录，最终路径是：

```
C:\Users\<你的用户名>\mpv-portable\mpv.exe
C:\Users\<你的用户名>\mpv-portable\d3dcompiler_43.dll
```

或者设置环境变量（适合不想放固定目录的情况）：

```powershell
[Environment]::SetEnvironmentVariable("LUMEN_MPV_PATH", "T:\apps\mpv\mpv.exe", "User")
```

### 4.4 ⚠️ 精简版 mpv 两条红线（务必遵守）

精简版裁剪了 OSC 和部分渲染器，**启动参数必须遵守**：

- ❌ **禁止加 `--osc`**（精简版无此选项，会导致 mpv 启动即 `Fatal error`）
- ❌ **`--vo` 只能用 `gpu-next`**（精简版无原生 `d3d11` VO）

这两条已固化在 `src-tauri/src/state.rs` 的 mpv 启动参数里，正常使用无需改动；但如果你
自己调 mpv 参数或改启动逻辑，务必遵守。

---

## 5. 首次运行项目

```bash
cd lumen-player

# 安装前端依赖
npm install

# 完整启动（前端 + Rust 后端，带热更新）
npm run tauri dev
```

> `npm run tauri dev` 首次会编译整个 Rust 后端（约 2–5 分钟），之后增量编译会快很多。

如果只想单独预览前端 UI（不含播放内核，浏览器打开 `http://localhost:1420`）：

```bash
npm run dev
```

---

## 6. 打包（含网络受限时的缓存方案）

### 6.1 正常打包

```bash
# 生成安装包（msi + nsis，取决于 tauri.conf.json 的 targets）
npm run tauri build

# 只生成 NSIS 安装包
npm run tauri build -- --bundles nsis
```

产物位置：`src-tauri/target/release/bundle/`。

> ⚠️ 本项目把 cargo 构建产物重定向到了 T 盘，见 `src-tauri/.cargo/config.toml`：
> ```toml
> [build]
> target-dir = "T:/lumen-player-target"
> ```
> 所以实际产物在 `T:\lumen-player-target\release\bundle\`。如果你没有 T 盘，**删掉这一行**
> 即可回落到默认的 `src-tauri/target/`。

### 6.2 网络受限：打包工具下载失败

Tauri 打安装包时，需要联网从 GitHub 下载两个打包工具，**国内网络经常连不上 GitHub**
导致 `Connection refused` 报错：

1. **WiX**（打 msi 用）：`wix314-binaries.zip`
2. **NSIS**（打 nsis 用）：`nsis-3.13.zip` + `nsis_tauri_utils.zip`

**解决方案：手动下载并放到 Tauri 缓存目录**（绕过联网下载）。

缓存目录固定为：

```
C:\Users\<你的用户名>\AppData\Local\tauri\
```

需要放置的结构：

```
C:\Users\<你的用户名>\AppData\Local\tauri\
├── NSIS-3.13\                              ← NSIS 本体
│   ├── makensis.exe
│   ├── Bin\ / Stubs\ / Plugins\ / Contrib\
│   └── ...
└── NSIS-plugins\
    └── nsis_tauri_utils-0.6.1\            ← Tauri NSIS 插件
        ├── Plugins\
        │   ├── amd64-unicode\nsis_tauri_utils.dll
        │   ├── x86-ansi\nsis_tauri_utils.dll
        │   └── x86-unicode\nsis_tauri_utils.dll
        └── nsis_tauri_utils.sha256
```

> 目录名**必须精确匹配**（`NSIS-3.13`、`nsis_tauri_utils-0.6.1`），这是 tauri-bundler
> 源码里的硬编码常量，错一个字符都会继续尝试联网下载。

**下载地址**（在能访问 GitHub 的环境下载，再拷到本机）：

| 文件 | URL |
|------|-----|
| NSIS 本体 | `https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip` |
| NSIS 插件 | `https://github.com/tauri-apps/nsis-tauri-utils/releases/download/nsis_tauri_utils-v0.6.1/nsis_tauri_utils.zip` |
| WiX（msi） | `https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip` |

> 💡 只想用 NSIS 安装包的话，**只需放 NSIS 两个文件**即可，WiX 可以不管。

### 6.3 安装包运行时的 mpv 依赖

**重要**：目前 `tauri.conf.json` 的 `bundle` 里**没有**把 mpv 打包进安装包。也就是说，
安装后的程序仍然依赖目标机器上有 mpv（按 §4.3 的三种查找方式之一）。

如果要做「开箱即用、安装即带 mpv」的安装包，需要额外两步（未实现）：

1. 在 `tauri.conf.json` 的 `bundle.resources` 里把 `mpv.exe` + `d3dcompiler_43.dll` 打包进去；
2. 改 `find_mpv()` 让它优先找「程序安装目录下自带的 mpv.exe」（相对当前 exe 路径）。

---

## 7. 文件关联（双击视频用 LUMEN Player 打开）

项目已在 `tauri.conf.json` 配置了 `fileAssociations`（mkv/mp4/avi/mov/webm 等）。**重新
打包安装后**，Windows 的「打开方式」菜单会列出 LUMEN Player，双击视频也能唤起它并
自动加载（后端通过读命令行参数 `argv[1]` 处理路径）。

> 已知边界：程序**已运行**时再次双击视频，会新开第二个进程窗口（能正常播放），
> 暂未做「复用已开窗口」的单实例逻辑。

---

## 8. 快速排错清单

| 症状 | 可能原因 | 解决 |
|------|----------|------|
| `cargo build` 报 `link.exe not found` | MSVC 工具链没装/没进 PATH | 回 §3，装 Build Tools 并进入 Dev Prompt |
| 报 `0x80070070` 磁盘空间不足 | Build Tools 装 C 盘满了 | 用 `--installPath` 装到其他盘 |
| 运行后打不开视频 | mpv 没被 `find_mpv()` 找到 | 回 §4.3，确认 mpv.exe 位置 |
| mpv 启动即 `Fatal error` | 加了 `--osc` 或用错 `--vo` | 回 §4.4 两条红线 |
| 打包 `Connection refused` | 连不上 GitHub 下打包工具 | 回 §6.2，手动放缓存 |
| 构建产物找不到 | target-dir 被指向 T 盘 | 回 §6.1，看 `.cargo/config.toml` |
| 全屏/最小化按钮报权限错误 | capability 缺权限 | 确认 `capabilities/default.json` 含 `core:window:allow-set-fullscreen` 等 |

---

## 9. 一页速查（最小可行步骤）

```powershell
# 1. 装 Node 22+、Rust、VS Build Tools（含 C++ 桌面开发）
# 2. 准备 mpv，放到 %USERPROFILE%\mpv-portable\mpv.exe
# 3. 进入项目
cd lumen-player
npm install
npm run tauri dev            # 运行
npm run tauri build -- --bundles nsis   # 打包（网络受限先做 §6.2 缓存）

# 4. 打包产物（若用了 target-dir 重定向）在 T:\lumen-player-target\release\bundle\
```
