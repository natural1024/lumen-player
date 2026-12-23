# LUMEN Player — P0 架构基线（冻结）

> 冻结时间：2026-12-23
> 状态：**M1 里程碑达成** —— PoC 通过，架构方案冻结。
> 本文件是 P1 及以后开发的参照系。后续任何架构级变更须先更新本文件并说明理由。

---

## 1. 冻结结论（一句话）

P0 已验证的核心命题成立：**Tauri 2 + WebView2 壳 + 外部精简 mpv 进程（`--wid` Win32 子窗口嵌入 + JSON IPC 控制）** 可在 Windows 上稳定合成视频画面并播放，架构方案 A 落地，无需退到备选方案 B/C。

---

## 2. 技术选型（已锁死）

| 层 | 选型 | 版本 | 锁定理由 |
|---|---|---|---|
| 壳层 | Tauri 2 | 2.13.1 | WebView2 渲染 UI，Rust 后端，包体小 |
| 前端 | React + TypeScript | 18 / 5.x | 组件化控制条/列表，Vite 构建 |
| 播放内核 | 外部 **mpv 进程**（非 libmpv FFI） | 精简编译版 | 进程隔离避免崩溃拖垮 UI；`--wid` 嵌入 + `--input-ipc-server` JSON IPC |
| 渲染 | `--vo=gpu-next`（libplacebo 后端） | — | HDR 元数据透传的唯一路径 |
| 画面合成 | Win32 `WS_CHILD` 子窗口 + `--wid` | — | **方案 A**：mpv 渲染到自有子窗口，压到 z-order 底部，前端 `.stage` 元素对齐 |
| 数据库 | SQLite（rusqlite） | — | 播放列表 + 观看历史 |
| 插件 | dialog / fs / opener / global-shortcut | — | 文件对话框、文件系统、全局热键 |

### 关键架构决策（为什么这么做）

1. **外部 mpv 进程，而非 libmpv FFI**：进程隔离，mpv 崩溃不影响 UI；用命名管道 JSON IPC 控制，避免 FFI 的生命周期管理复杂度。
2. **`--wid` 传的是自有 WS_CHILD 子窗口，不是顶层窗口**：顶层窗口 client 区被 wry 的 `WRY_WEBVIEW` 子窗口占据，直接传顶层 HWND 会报 `unable to create window!`。因此 `window_host.rs` 额外创建一个子窗口、压到 z-order 底部，再传给 mpv。
3. **视频 host 子窗口必须在主线程创建**：Win32 窗口消息泵绑定创建线程，故 `create_video_host`（主线程）与 `start_mpv`（可阻塞线程）拆开。
4. **精简版 mpv 裁剪了 OSC**：启动参数**禁止**再出现 `--osc`（该选项不存在，会导致 mpv 启动即 `Fatal error` 退出）。
5. **前端状态轮询间隔 1s**：每次轮询发 4 条 mpv 属性查询，250ms 会无意义地压 IPC 线程；进度条不需要亚秒更新。

---

## 3. 模块边界（当前实现）

```
src-tauri/src/
├── main.rs          # 进程入口 + 冷启动埋点
├── lib.rs           # Builder 装配：插件 + 命令注册 + setup（缓存 HWND / 初始化 DB）
├── state.rs         # AppState(Arc)：mpv 进程/IPC/db/各 HWND 的 Mutex 封装 + find_mpv + ensure_mpv
├── mpv.rs           # MpvHandle：JSON IPC 读写、属性查询、命令发送
├── commands.rs      # 22 个 #[tauri::command]：播放控制/媒体库/字幕/观看记忆/合成
├── window_host.rs   # Win32：子窗口创建/销毁/尺寸同步/DPI
├── diag.rs          # 诊断日志（硬编码 C:\Users\<user>\lumen-diag.log）
└── perf.rs          # 冷启动打点（写同一 diag 日志）

src/（前端）
├── App.tsx          # 布局装配，打开文件按钮
├── components/      # TitleBar / PlayerStage / Controls / Playlist
├── hooks/usePlayer.ts # 合成初始化 + 状态轮询 + 播放控制
└── lib/             # tauri.ts（IPC 封装）/ types.ts / format.ts
```

### IPC 命令清单（22 个，已注册）

- 播放控制：`open_file` `play` `pause` `toggle_play` `stop` `seek` `set_volume` `set_speed` `set_hwdec` `get_state`
- 媒体库：`list_playlist` `add_to_playlist` `remove_from_playlist` `play_playlist_item`
- 字幕：`list_subtitles` `select_subtitle` `find_local_subtitles`
- 观看记忆：`get_watch_progress` `save_watch_progress`
- 画面合成：`attach_video` `start_synthesis` `sync_video_size` `set_video_rect` `app_ready`

---

## 4. mpv 启动参数（固化）

```text
--idle=yes
--vo=gpu-next
--hwdec=auto-safe
--keep-open=yes
--input-terminal=no
--osd-level=0
--wid=<video-host 子窗口 HWND>
--input-ipc-server=<唯一命名管道>
```

**红线**：不得加 `--osc`（精简版已裁剪）；`--vo` 只能用 `gpu-next`（精简版无原生 `d3d11` VO）。

---

## 5. 已知缺陷（冻结时点，如实记录）

| 缺陷 | 影响 | 状态 |
|---|---|---|
| D3D11VA 硬解缺失 | 高分辨率视频只能软解，CPU 占用高 | **已并入优化项**：砍 Vulkan + 补 `-Dd3d11/-Dd3d-hwaccel` 的新构建正在 GitHub 编译，出产物后换 exe 复验 |
| 精简版裁剪 OSC | 无 OSC 屏控（自有 React 控制条替代） | 已适配（移除 `--osc`），非缺陷 |
| 4K HDR 无闪烁未验收 | T0.2 验收项未闭合 | 待提供 4K HDR 样本复验 |
| 冷启动 / 包体基线未量化 | T0.3 未闭环 | 待测（非阻塞 P1） |

---

## 6. 冻结声明

以下内容在进入 P1 后**不再变更**（除非有明确的新风险证据）：

1. 壳层 = Tauri 2 + React（不改 Electron/纯原生）。
2. 播放内核 = 外部精简 mpv 进程（不改 libmpv FFI、不改自研 FFmpeg）。
3. 画面合成 = 方案 A（`--wid` WS_CHILD 子窗口），不退方案 B/C。
4. 渲染 = `gpu-next`（libplacebo），HDR 依赖它。
5. mpv 体积策略 = 编译期白名单裁剪（方案 B+），锁定 shinchiro fork 的 `FFMPEG_MINIMAL`/`MPV_MINIMAL`。

**可变项（P1+ 允许演进）**：UI 组件、主题引擎、媒体库扫描、字幕引擎、画中画、输入管理、投屏（v1.1）、打包签名。
