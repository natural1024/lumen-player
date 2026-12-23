# LUMEN Player — 开发问题记录

> 记录开发过程中踩过的坑、根因分析与最终解法。按主题分类，方便日后回查。

---

## 一、画面合成（Tauri + mpv 嵌入）

### 1. 全屏后视频未铺满，左侧/顶部透明
- **现象**：快速点按全屏按钮时偶现，视频缩在右下，其余区域透明。
- **根因**（两个叠加）：
  1. 全屏时 titlebar/playlist 仅 `opacity: 0`，布局占位仍保留（标题栏 38px、列表 232px），`.stage` 根本没铺满。
  2. `PlayerStage` 用 `getBoundingClientRect()` 测量 `.stage`，全屏动画是异步的，`ResizeObserver` 在动画**中途**用中间态 rect 推送了视频窗口位置。
- **解法**：
  1. 全屏时 titlebar/playlist 改 `display: none`，真正移除占位。
  2. `PlayerStage` 新增 `fullscreen` prop，全屏时直接推送全窗口物理像素 rect `(0, 0, innerWidth×dpr, innerHeight×dpr)`，绕开中间态测量。

### 2. 设置菜单（clip-path 裁剪 fixed 定位）
- **现象**：点设置按钮菜单不弹出，多轮排查。
- **根因**：`.pixel-panel` 的 `clip-path: polygon(...)` 会裁剪**所有后代**，包括 `position: fixed` 的元素。
- **解法**：用 React Portal（`createPortal`）把设置菜单渲染到 `document.body`，脱离被裁剪的容器。

### 3. mpv `loadfile` 不重置 `pause` 属性
- **现象**：暂停后点列表其他视频项，画面仍是暂停态。
- **根因**：mpv 的 `pause` 是持久属性，`loadfile` 换文件不会重置它。
- **解法**：`open_file` 里 `loadfile` 之后显式调用 `play()`（`set_property pause false`）。

---

## 二、键盘 / 快捷键

### 4. 左右键失灵
- **现象**：点击进度条后左右键失效，重点快进后恢复。
- **根因**（两个）：
  1. `useShortcuts` 的 `useEffect([deps])` 内联对象 + stale closure。
  2. range input（进度条）获得焦点后，被 `if (tagName === "INPUT") return` 拦截。
- **解法**：`depsRef` 追踪最新依赖 + guard 只拦文本类输入框 + 后端相对 seek（`seek <delta> relative`）摆脱前端 position 状态依赖。

### 5. F 键全屏不同步 React state
- **现象**：F 键全屏后，沉浸逻辑和 ESC 退出判断失效。
- **根因**：F 键直接调 `window.ts::toggleFullscreen()`，只改窗口状态，不更新 React 的 `fullscreen` state。
- **解法**：`useShortcuts` 增加 `onToggleFullscreen` 回调，F 键改走 App 的 `handleToggleFullscreen` 同步 state。

### 6. 全屏权限缺失
- **现象**：全屏按钮报错 `window.set_fullscreen not allowed`。
- **根因**：Tauri 2 capability 文件 `default.json` 缺 `core:window:allow-set-fullscreen` / `allow-is-fullscreen`。
- **解法**：补上这两项权限（需重编译重启生效）。

---

## 三、主题系统

### 7. 自定义调色板主色失效
- **现象**：调色板里改主色，肉眼没变化，只有次色生效。
- **根因**：`applyVars` 末尾 `if (accent) root.style.setProperty("--pink", accent)`，强调色（accent）和主色（custom.pink）都写同一个 `--pink` 变量，互相覆盖。
- **解法**：强调色只在**非 custom 主题**下覆盖 `--pink`，自定义主题下三者（主/次/青）完全独立。
- **附注**：青色（`--cyan`）逻辑上一直正常，只是 UI 里 `var(--cyan)` 引用太少（`.speed` / `.notice-ok` 两处小字），肉眼难察觉。

---

## 四、播放逻辑

### 8. 续播「只记住第一条」
- **现象**：只有第一条视频记住了进度，后面几条都不记住。
- **根因**：进度靠 5 秒一次的定时器落盘；第一条停留久（定时器触发多次），后面切得快，切换动作发生在两次定时器之间，旧视频进度还没存就被覆盖。
- **解法**：`usePlayer::openFile` 开头，切换视频**前**先保存当前视频最后进度（切走即落盘），再加载新视频。

### 9. 连播检测从「时间逼近」改为「真实 EOF」
- **现象**：用 `position >= duration - 1` 近似判断播放结束，seek 到结尾会误触发连播。
- **解法**：后端 `get_state` 读 mpv 的 `eof-reached` 属性，前端用 false→true 上升沿触发连播，精确且不误判。

### 10. 播完最后一条再点播放卡死
- **现象**：视频播完停在最后一帧，再点播放无反应（`--keep-open=yes` 下 eof 状态，`toggle_pause` 会「继续播放」到无处可播）。
- **解法**：`toggle_play` 检测 `eof-reached` 为 true 时，先 `seek(0)` 再 `play()`（从头重播）；`get_state` 在 eof 时把 status 修正为 `paused`，让按钮正确显示「播放」。

---

## 五、样式 / 构建

### 11. 倍速按钮文字溢出
- **现象**：倍速按钮文字 `1.50×` 溢出。
- **根因**：`.control-row .px-btn` 全局固定 `width: 30px`，装不下带边框的 5 字符文本。
- **解法**：`.px-btn.speed` 单独 `width: auto` + `min-width: 44px`，并用 `formatSpeed` 去掉尾随零（`1.50×` → `1.5×`）。

### 12. esbuild CSS 语法警告（孤立 `}`）
- **现象**：`vite build` 报 `Unexpected "}"`。
- **根因**：`styles.css` 里 `.thumb` 规则后多了一个历史遗留的孤立 `}`。
- **解法**：删掉冗余括号。

### 13. PNG 类型声明缺失
- **现象**：导入 PNG 报类型错误。
- **解法**：`vite-env.d.ts` 加 `/// <reference types="vite/client" />`。

---

## 六、环境 / 工具链

### 14. MSVC 生成工具安装（磁盘空间）
- **现象**：`winget install BuildTools` 报退出码 `2147942512`（0x80070070，磁盘空间不足）。
- **解法**：C 盘不足时用 `--installPath T:\VSBuildTools` + `--nocache`，只装 `VC.Tools.x86.x64` 和 `Windows11SDK.22621` 两个组件。

### 15. mpv 精简版裁剪了 OSC
- **红线**：启动参数**禁止**加 `--osc`（精简版无此选项，会导致 mpv 启动即 `Fatal error`）。
- **红线**：`--vo` 只能用 `gpu-next`（精简版无原生 `d3d11` VO）。

---

## 经验总结（通用方法论）

1. **clip-path 会裁剪所有后代**（含 fixed），弹窗/菜单类浮层要么放容器外，要么 Portal 到 body。
2. **窗口尺寸/全屏类布局**，别依赖「即时测量」，要给最终态一个补偿（rAF 或显式推全窗口 rect）。
3. **外部进程的属性**（如 mpv 的 `pause`/`eof-reached`）往往有持久性，换文件/操作后要显式重置，不能假设自动复位。
4. **进度保存**要「切走即落盘」，不能只靠定时器，否则快速切换会丢数据。
5. **状态同步**要警惕 stale closure 和「改了原生状态没同步 React state」两类经典问题。
