# LUMEN Player — 重要文件说明

> 按职责说明关键文件的作用，方便定位代码。

---

## 一、前端核心文件

| 文件 | 职责 | 关键点 |
|------|------|--------|
| `src/App.tsx` | 应用编排中枢 | 布局装配、打开/选择视频、自动连播逻辑、全屏状态、弹窗管理 |
| `src/components/PlayerStage.tsx` | 播放舞台 | mpv 视频窗口对齐 `.stage`、背景图显示（`customBg ?? remWatercolor`）、大播放/打开按钮 |
| `src/components/Controls.tsx` | 控制条 | 进度条、播放/停止/seek、倍速循环切换、音量、画中画、全屏 |
| `src/components/Playlist.tsx` | 播放列表 | 置顶文件夹（懒加载）+ 最近访问分区、右键菜单、删除、active 高亮 |
| `src/components/TitleBar.tsx` | 标题栏 | 拖拽区、窗口控制按钮、设置菜单（Portal 渲染到 body） |
| `src/components/ThemePanel.tsx` | 主题弹窗 | 三预设主题 + 自定义调色板（主/次/青三色） |
| `src/components/BackgroundPanel.tsx` | 背景图弹窗 | 选择图片 + 恢复默认 |
| `src/components/ShortcutPanel.tsx` | 快捷键面板 | `?` 弹出，展示全部快捷键 |

## 二、前端 Hooks

| 文件 | 职责 |
|------|------|
| `src/hooks/usePlayer.ts` | 播放状态 1s 轮询 + 全部播放操作（openFile/togglePlay/stop/seek/setVolume/setSpeed）+ 进度保存（5s 定时 + 切走即存） |
| `src/hooks/useImmersive.ts` | 全屏沉浸：只依赖 fullscreen，无操作 1s 隐藏 UI，鼠标移动唤起 |
| `src/hooks/useShortcuts.ts` | 全局快捷键：空格/方向键/音量/F 全屏，含 `onToggleFullscreen` 回调 |

## 三、前端 Lib

| 文件 | 职责 |
|------|------|
| `src/lib/tauri.ts` | 全部 IPC command 的类型安全封装 |
| `src/lib/types.ts` | 共享类型（PlaybackState / MediaInfo / PlaylistItem 等）+ 默认值 |
| `src/lib/theme.ts` | 主题引擎：预设主题 + 自定义调色板 + CSS 变量注入 + 持久化 |
| `src/lib/background.ts` | 背景图 zustand store（持久化 custom dataURL） |
| `src/lib/image.ts` | 图片压缩工具（选图 → 缩放 → dataURL） |
| `src/lib/pixel-icons.tsx` | 像素风 SVG 图标库（播放/暂停/音量/全屏等） |
| `src/lib/window.ts` | 窗口控制（toggleFullscreen / isFullscreen / 画中画） |
| `src/lib/format.ts` | 时间格式化等纯函数 |

## 四、后端核心文件（Rust）

| 文件 | 职责 |
|------|------|
| `src-tauri/src/main.rs` | 进程入口 + 冷启动埋点 |
| `src-tauri/src/lib.rs` | Tauri Builder 装配：插件注册、命令注册、setup（缓存 HWND、初始化 DB） |
| `src-tauri/src/state.rs` | AppState(Arc)：mpv 进程/IPC/db/HWND 的 Mutex 封装、find_mpv、ensure_mpv、SQLite 建表 |
| `src-tauri/src/mpv.rs` | MpvHandle：JSON IPC 读写、属性查询、命令发送 |
| `src-tauri/src/commands.rs` | 全部 `#[tauri::command]`：播放控制/媒体库/观看记忆/画面合成 |
| `src-tauri/src/window_host.rs` | Win32 子窗口创建/销毁/尺寸同步/DPI |
| `src-tauri/src/diag.rs` | 诊断日志 |
| `src-tauri/src/perf.rs` | 冷启动打点 |

## 五、关键后端命令实现要点

| 命令 | 要点 |
|------|------|
| `open_file` | `loadfile` + 显式 `play()`（重置 pause）+ 续播 seek（读 watch_history） |
| `toggle_play` | 检测 `eof-reached`，true 则 `seek(0)` + `play()`（从头重播） |
| `get_state` | 读 time-pos/duration/volume/speed/eof-reached，eof 时 status 修正为 paused |
| `save_watch_progress` | UPSERT 到 watch_history（path 主键） |

## 六、配置文件

| 文件 | 作用 |
|------|------|
| `src-tauri/tauri.conf.json` | 窗口（无边框 + 透明）、打包配置 |
| `src-tauri/capabilities/default.json` | 权限（含全屏权限） |
| `src-tauri/Cargo.toml` | Rust 依赖与 release 优化 |
| `vite.config.ts` | Vite 配置（端口 1420） |
| `package.json` | 前端依赖与脚本 |
