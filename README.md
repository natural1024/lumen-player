# LUMEN Player

一个运行在 Windows 上的现代化本地视频播放器。**Tauri 2 + React + 精简版 mpv**，界面走像素格子 + 二次元风格。

> 个人学习项目，不商用。二期（用户交互）已完成。

## 特性

- 🎬 本地视频播放：打开、播放/暂停、seek、音量、倍速（0.5×–2.0×）、全屏沉浸
- 📂 播放列表：最近访问 + 置顶文件夹（懒加载扫描视频）
- ⏯️ 自动连播：顺序播放，最后一条播完停在结尾，再点播放从头重播
- 🕘 续播记忆：每条视频记住进度，下次打开继续播放
- 🎨 主题系统：三套预设 + 自定义调色板，即时生效并持久化
- 🖼️ 自定义背景图：可替换默认背景，随时恢复
- ⌨️ 全局快捷键：空格播放/暂停、←→快进快退、↑↓音量、F 全屏、ESC 退出、`?` 查看全部

## 技术栈

| 层 | 选型 |
|----|------|
| 壳层 | Tauri 2（无边框 + 透明窗口） |
| 前端 | React 19 + TypeScript + Vite |
| 播放内核 | 外部精简版 mpv（`--wid` 嵌入 + JSON IPC） |
| 渲染 | `--vo=gpu-next`（libplacebo） |
| 数据库 | SQLite（播放列表 / 观看历史 / 文件夹） |

## 环境要求

- **Windows 10/11**
- **Node.js 22+**
- **Rust 1.77+** + MSVC 生成工具（含 Windows 11 SDK）
- **mpv** 可执行文件（默认 `~/mpv-portable/mpv.exe`，或用环境变量 `LUMEN_MPV_PATH` 指定）

## 快速开始

```bash
npm install
npm run tauri dev    # 完整启动（含 Rust 后端）
```

只想预览前端 UI（不含播放内核）：

```bash
npm run dev          # 浏览器打开 http://localhost:1420
```

## 生产构建

```bash
npm run tauri build
```

产物在 `src-tauri/target/release/bundle/`。

## 文档

| 文档 | 说明 |
|------|------|
| [立项文档](doc/01-project-brief.md) | 项目初衷、目标与阶段规划 |
| [开发问题记录](doc/02-dev-issues.md) | 踩坑记录与解决方案 |
| [技术架构](doc/03-architecture.md) | 技术栈、模块边界、目录结构 |
| [重要文件说明](doc/04-key-files.md) | 关键文件与命令职责 |
| [环境准备方案](doc/05-environment-setup.md) | 从零搭建环境：工具链、mpv、打包与网络受限缓存方案 |

## 贡献

见 [CONTRIBUTING.md](CONTRIBUTING.md)。本项目采用 [MIT 协议](LICENSE)。

## 已知限制

- 仅支持 Windows（未做跨平台适配）
- 硬解（D3D11VA）依赖新版 mpv 构建，当前默认软解
- 4K HDR 无闪烁尚未完整验收
