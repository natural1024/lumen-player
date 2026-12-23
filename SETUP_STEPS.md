# LUMEN Player — 手动安装剩余依赖与启动步骤

> 只差一步：**MSVC C++ 生成工具**需要管理员权限（UAC），自动化环境提权被拒（退出码 1602），由你手动完成即可。
> 以下路径均基于本机：`C:\Users\naturalshen\WorkBuddy\spaces\2026_11_26_03-41-38\lumen-player`

## 一、已经做好的部分（不用重复装）

| 项目 | 状态 | 位置 / 版本 |
| --- | --- | --- |
| Rust 工具链 | 已装 | `rustc 1.100.1`，默认 `stable-x86_64-pc-windows-msvc` |
| mpv 播放内核 | 已装（便携版，免管理员） | `C:\Users\naturalshen\mpv-portable\mpv.exe`，v0.42.0 |
| Cargo 国内镜像 | 已配 | `~/.cargo/config.toml` → rsproxy.cn |
| Rust 依赖 | 已预拉取 | `cargo fetch` 完成，首次编译不再等下载 |
| 前端依赖与构建 | 已验证 | `npm run build` 通过（gzip 后 JS 76 KB） |
| Tauri CLI | 已就绪 | `node_modules/.bin/tauri` |
| mpv IPC PoC | 已验证通过 | 命名管道 `\\.\pipe\lumen-poc` 返回 `{"data":"mpv v0.42.0-269-gafd386480","request_id":1,"error":"success"}` |

顺带修了两处代码问题：`state.rs` 中 `.args([...])` 混用 `&str` / `&String` 的编译错误；新增 `find_mpv()`，按 `LUMEN_MPV_PATH` → `~/mpv-portable/mpv.exe` → PATH 的顺序定位 mpv，所以便携版无需改系统 PATH。

## 二、唯一需要你做的：安装 MSVC 生成工具

### 方式 A：管理员终端 + 一条命令（推荐）

1. `Win + X` → 选择 **终端(管理员)** 或 **Windows PowerShell(管理员)**，UAC 弹窗点「是」。
2. 执行：

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools -e --accept-source-agreements --accept-package-agreements --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

`--includeRecommended` 会带上 **Windows 11 SDK**，这个不能省，缺了会在链接阶段报找不到 `kernel32.lib` 等库。安装需下载约 2–3 GB，静默无界面，等命令自行结束即可。

### ⚠ 如果报退出码 2147942512（0x80070070 = 磁盘空间不足）

本机实测：**C 盘仅剩 5.3 GB**，而完整工作负载需要 8–15 GB；T 盘有 77.8 GB 空闲。改用下面的精简命令，把 VS 主体装到 T 盘、组件只装必需两项、不缓存下载包：

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools -e --accept-source-agreements --accept-package-agreements --override "--quiet --wait --norestart --nocache --installPath T:\VSBuildTools --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.22621"
```

三个改动的含义：
- `--installPath T:\VSBuildTools`：VS 主体（MSVC 编译器、链接器、CRT 库）装到 T 盘
- 去掉 `--includeRecommended`，改为只加两个组件：`VC.Tools.x86.x64`（MSVC 工具集）和 `Windows11SDK.22621`（系统库），体积最小且够 Tauri 编译用
- `--nocache`：不在 C 盘 `ProgramData` 缓存下载包（若提示参数无效，去掉即可）

**Windows SDK 仍会强制占 C 盘 `C:\Program Files (x86)\Windows Kits\10` 约 1–2 GB**，C 盘现有 5.3 GB 足够。若提示参数无效或仍报空间不足，先手动腾一点 C 盘空间（如清空 `%TEMP%`）再重试。

装好之后，如果 `npm run tauri dev` 仍报 `link.exe not found`，说明 rustc 没探测到自定义安装路径：从开始菜单打开 **x64 Native Tools Command Prompt for VS 2022**，在这个终端里执行 `npm run tauri dev`，环境变量就齐了。

### 方式 B：图形界面勾选（下载源同上）

双击已下载的引导程序：

```
%TEMP%\WinGet\Microsoft.VisualStudio.2022.BuildTools.17.14.47\vs_BuildTools.exe
```

在安装器里勾选 **「使用 C++ 的桌面开发」(Desktop development with C++)**，并在右侧确认勾上：
- `MSVC v143 - VS 2022 C++ x64/x86 生成工具`
- `Windows 11 SDK`（或 Windows 10 SDK，10.0.22621 及以上）

然后点安装。

### 装完验证

**关掉当前终端重新开一个**（让环境变量生效），然后：

```powershell
where.exe cl
```

能打印出 `...\VC\Tools\MSVC\<版本>\bin\Hostx64\x64\cl.exe` 即为成功。或者直接进到下一步，编译能过就说明环境齐了。

## 三、启动 tauri dev

普通权限终端即可（不需要管理员）：

```bash
cd C:/Users/naturalshen/WorkBuddy/spaces/2026_11_26_03-41-38/lumen-player
npm run tauri dev
```

预期顺序：
1. Vite 起在 `http://localhost:1420`
2. Rust 后端开始编译（依赖已缓存，首次仍需约 5–15 分钟，`src-tauri/target/` 会生成）
3. 弹出 1200×720 的无边框播放器窗口，标题栏可拖拽 / 最小化 / 最大化 / 关闭

只想看 UI 不编译 Rust：`npm run dev`，浏览器打开 `http://localhost:1420`。

## 四、运行后怎么验证播放内核

界面上点 **OPEN FILE** 选一个本地视频，此时 `ensure_mpv()` 才会启动 mpv 进程（带 `--input-ipc-server=\\.\pipe\lumen-mpv`），并通过命名管道下发 `loadfile` / `pause` / `seek` 等命令。

注意：**mpv 目前是独立窗口渲染**，画面尚未合成进 WebView2——这正是 T0.2 PoC 之后要攻克的 P0 关键路径。IPC 通路已验证可用，剩下的是 `vo=gpu-next` 与 WebView2 的合成方案。

## 五、常见报错对照

| 报错 | 原因 / 处理 |
| --- | --- |
| 退出码 `2147942512` (`0x80070070`) | 磁盘空间不足，C 盘不够；用上面的 `--installPath T:` 精简命令 |
| `linker 'link.exe' not found` | MSVC 没装好、装完没重开终端，或自定义路径没被探测到（改用 x64 Native Tools 终端） |
| `LNK1104: cannot open file 'kernel32.lib'` | 缺 Windows 11 SDK，用 VS 安装器补勾 SDK |
| `failed to spawn mpv` | 便携版路径不对，设 `LUMEN_MPV_PATH=C:\Users\naturalshen\mpv-portable\mpv.exe` |
| `mpv IPC pipe did not become available` | 管道被占用或旧 mpv 残留，任务管理器结束 mpv.exe 后重试 |
| 前端报 `invoke` 不可用 | 说明是在浏览器里跑的，IPC 只在 Tauri 窗口内有效 |

## 六、装好后告诉我

MSVC 装完、`npm run tauri dev` 跑起来之后，把编译输出或窗口截图发我，我接着做 P0 的画面合成验证，以及后续 P1 播放核心的实机联调。
