# LUMEN Player — 技术架构

> 当前技术栈、模块边界与完整目录结构。本文件是理解代码的入口。

---

## 一、技术栈

| 层 | 选型 | 版本 |
|----|------|------|
| 壳层 | Tauri 2（无边框窗口 + 透明 WebView） | 2.13.1 |
| 前端 | React + TypeScript + Vite | React 19 / TS 5.9 / Vite 7 |
| 状态管理 | zustand（主题/背景图持久化） | 5.x |
| 播放内核 | 外部精简版 **mpv** 进程（`--wid` 嵌入 + JSON IPC） | v0.42.0 |
| 渲染 | `--vo=gpu-next`（libplacebo） | — |
| 数据库 | SQLite（rusqlite） | 0.31 |
| 后端语言 | Rust | 1.77+ |
| 插件 | dialog / fs / opener / global-shortcut | — |

## 二、核心架构决策

1. **外部 mpv 进程**（非 libmpv FFI）：进程隔离，命名管道 JSON IPC 控制。
2. **画面合成「方案 A」**：Win32 `WS_CHILD` 子窗口 + `--wid`，压 z-order 底部，前端 `.stage` 对齐。
3. **`gpu-next` 渲染**：HDR 元数据透传唯一路径。
4. **前端状态轮询 1s**：每次轮询 4 条 mpv 属性查询，进度条无需亚秒更新。
5. **零位图 UI**：像素风靠 CSS 网格/描边/字体，仅蕾姆背景一张 AVIF（89.5KB）。

## 三、完整目录结构

```
lumen-player/
├── src/                          # 前端（React + TS）
│   ├── App.tsx                   # 布局装配 + 状态编排 + 自动连播
│   ├── main.tsx                  # React 入口
│   ├── styles.css                # 全部样式（像素设计系统 + 主题变量）
│   ├── vite-env.d.ts             # Vite 类型声明
│   ├── assets/
│   │   └── rem-watercolor.avif   # 默认背景图（二次元蕾姆，89.5KB）
│   ├── components/
│   │   ├── TitleBar.tsx          # 无边框标题栏（拖拽/窗口控制/设置菜单）
│   │   ├── PlayerStage.tsx       # 播放舞台（mpv 嵌入 + 背景图 + 大按钮）
│   │   ├── Controls.tsx          # 控制条（进度/播放/倍速/音量/全屏）
│   │   ├── Playlist.tsx          # 播放列表（置顶文件夹 + 最近访问）
│   │   ├── ThemePanel.tsx        # 主题弹窗（三预设 + 自定义调色板）
│   │   ├── ShortcutPanel.tsx     # 快捷键弹窗（`?`）
│   │   ├── BackgroundPanel.tsx   # 背景图弹窗（选图 + 恢复默认）
│   │   └── LoadingPixel.tsx      # 像素加载动画
│   ├── hooks/
│   │   ├── usePlayer.ts          # 播放状态轮询 + 全部播放操作 + 进度保存
│   │   ├── useImmersive.ts       # 全屏沉浸（鼠标唤起/自动隐藏）
│   │   └── useShortcuts.ts       # 全局快捷键（空格/方向键/F 等）
│   └── lib/
│       ├── tauri.ts              # IPC command 类型安全封装
│       ├── types.ts              # 共享类型（PlaybackState/MediaInfo 等）
│       ├── theme.ts              # 主题引擎（预设 + 自定义 + 持久化）
│       ├── background.ts         # 背景图 zustand store（持久化）
│       ├── image.ts              # 图片压缩工具（选图 → dataURL）
│       ├── pixel-icons.tsx       # 像素风 SVG 图标库
│       ├── window.ts             # 窗口控制（全屏/画中画）
│       └── format.ts             # 时间格式化等工具
│
├── src-tauri/                    # 后端（Rust）
│   ├── src/
│   │   ├── main.rs               # 进程入口 + 冷启动埋点
│   │   ├── lib.rs                # Builder 装配（插件/命令/setup）
│   │   ├── state.rs              # AppState + SQLite 初始化 + mpv 进程管理
│   │   ├── mpv.rs                # mpv JSON IPC 客户端
│   │   ├── commands.rs           # 全部 #[tauri::command] 实现
│   │   ├── window_host.rs        # Win32 子窗口创建/尺寸/DPI
│   │   ├── diag.rs               # 诊断日志
│   │   └── perf.rs               # 冷启动打点
│   ├── capabilities/default.json # 权限配置
│   ├── Cargo.toml                # Rust 依赖
│   ├── tauri.conf.json           # 窗口/打包配置
│   └── icons/                    # 应用图标
│
├── scripts/gen-icons.mjs         # 图标生成脚本
├── doc/                          # 项目文档（立项/问题记录/架构/文件说明）
├── index.html                    # Vite HTML 入口
├── package.json                  # 前端依赖与脚本
├── tsconfig.json                 # TS 配置
└── vite.config.ts                # Vite 配置
```

## 四、数据模型（SQLite）

| 表 | 用途 | 关键字段 |
|----|------|---------|
| `playlist` | 最近访问播放列表 | id / path / title / duration / added_at |
| `watch_history` | 观看进度（续播） | path（主键）/ seconds / updated_at |
| `folders` | 置顶文件夹 | id / path / added_at |

## 五、IPC 命令清单

**播放控制**：`open_file` `play` `pause` `toggle_play` `stop` `seek` `seek_by` `set_volume` `set_speed` `set_hwdec` `get_state`

**媒体库**：`list_playlist` `add_to_playlist` `remove_from_playlist` `clear_playlist` `add_folder` `list_folders` `remove_folder` `list_folder_videos`

**观看记忆**：`get_watch_progress` `save_watch_progress`

**画面合成**：`attach_video` `start_synthesis` `sync_video_size` `set_video_rect` `app_ready`

## 六、mpv 启动参数（红线）

```text
--idle=yes --vo=gpu-next --hwdec=auto-safe --keep-open=yes
--input-terminal=no --osd-level=0 --wid=<子窗口HWND> --input-ipc-server=<命名管道>
```

- ❌ 禁止 `--osc`（精简版已裁剪，会导致启动崩溃）
- ❌ `--vo` 只能用 `gpu-next`
