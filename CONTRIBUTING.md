# 贡献指南

感谢你对 LUMEN Player 的关注。这是一个个人学习项目，欢迎交流与改进。

## 环境准备

1. 安装 [Node.js 22+](https://nodejs.org)
2. 安装 [Rust 1.77+](https://rustup.rs)
3. 安装 [MSVC 生成工具](https://visualstudio.microsoft.com/visual-cpp-build-tools/)（Windows）
4. 准备 mpv 可执行文件（默认查找 `~/mpv-portable/mpv.exe`，或用 `LUMEN_MPV_PATH` 指定）

## 本地开发

```bash
npm install
npm run tauri dev   # 完整启动（含 Rust 后端）
npm run dev         # 仅前端 UI 预览
```

## 代码规范

- 前端：TypeScript + React，组件放在 `src/components/`，hooks 放 `src/hooks/`
- 后端：Rust，命令实现集中在 `src-tauri/src/commands.rs`
- 提交前确保通过：`npm run build` + `cargo check`（在 `src-tauri/` 下）

## 提交流程

1. Fork 本仓库
2. 创建功能分支
3. 提交清晰的 commit message
4. 发起 Pull Request

## 架构约定

- 播放内核固定为「外部 mpv 进程 + JSON IPC」，不改 libmpv FFI
- mpv 启动参数**禁止加 `--osc`**，`--vo` 只能用 `gpu-next`
- UI 保持像素风，优先矢量绘制，避免引入大体积位图

详细架构见 [`doc/03-architecture.md`](doc/03-architecture.md)。
