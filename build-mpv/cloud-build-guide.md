# LUMEN Player — 方案 B+ 云端编译指南

> 目标：通过 GitHub Actions 云端编译出**精简 mpv.exe**，替换当前 123MB 官方全量构建。
> 改造基于 `shinchiro/mpv-winbuild-cmake`（已在本目录 `mpv-winbuild-cmake/` 完成）。

## ✅ 编译状态（2026-12-23 更新）

**已成功编译出精简 mpv**，实际产物：

| 指标 | 官方全量 | 精简版 | 降幅 |
|---|---|---|---|
| mpv.exe | 123 MB | **45.3 MB** | **63%** |
| d3dcompiler_43.dll | 4.4 MB | 4.4 MB | — |
| 7z 压缩包 | ~33 MB | **13.55 MB** | 59% |

> 45.3MB 高于最初预估的 20–25MB，因精简分支**保留了 Vulkan/GPU 渲染链**（shaderc/spirv-cross/libplacebo/glslang），这是 `gpu-next` 渲染器必需。完整问题排查过程见 [build-debug-log.md](./build-debug-log.md)。

---

## 一、改造内容（已完成的代码改动）

| 文件 | 改动 |
|---|---|
| `packages/ffmpeg.cmake` | 新增 `FFMPEG_MINIMAL` 选项：`--disable-everything` 白名单，只编常见格式解码器，关全部 encoder/muxer/冷门库 |
| `packages/mpv.cmake` | 新增 `MPV_MINIMAL` 选项：关 lua/js/libarchive/dvdnav/bluray/cdda/libmpv，strip 去符号 |
| `packages/openssl.cmake` | 新增 `MPV_MINIMAL` 选项：关 `enable-brotli`（修复 curl 链接 undefined reference） |
| `packages/curl.cmake` | 新增 `MPV_MINIMAL` 选项：关 HTTP/3（ngtcp2/nghttp3）+ brotli |
| `.github/workflows/mpv_minimal.yml` | 手动触发 CI，编译精简 mpv 并上传产物 |

默认模式（`FFMPEG_MINIMAL=OFF` / `MPV_MINIMAL=OFF`）与 shinchiro 原版完全一致，不影响原构建。

---

## 二、触发云端编译（三步）

### 第 1 步：把仓库推到你的 GitHub

```bash
cd mpv-winbuild-cmake
# 在 GitHub 网页上新建一个空仓库（例如 naturalshen/mpv-winbuild-cmake）
git remote add origin https://github.com/<你的用户名>/mpv-winbuild-cmake.git
git push -u origin master
```

### 第 2 步：手动触发 workflow

1. 打开 GitHub 仓库 → **Actions** 标签页
2. 左侧找到 **"mpv minimal (LUMEN B+)"**
3. 点 **Run workflow**，架构选 `x86_64`（或 `x86_64_v3`），点绿色 **Run workflow**

### 第 3 步：下载产物

编译完成后（约 30–60 分钟，取决于 GitHub runner 速度），在 workflow 运行页底部 **Artifacts** 区下载 `mpv-minimal-x86_64`，解压得到 `mpv.exe` + `d3dcompiler_43.dll`。

---

## 三、验证产物

下载后替换本地 mpv，验证：

```bash
# 1. 确认体积（目标 20–25MB，原 123MB）
ls -la mpv.exe

# 2. 确认版本与解码器
mpv.exe --version

# 3. 逐个播放测试（对应 format-whitelist.md 的回归清单）
mpv.exe 1.mp4        # h264
mpv.exe sample.mkv   # hevc
mpv.exe sample.webm  # vp9
mpv.exe sample.m4a   # aac
```

---

## 四、替换到 LUMEN Player

1. 把精简 `mpv.exe` + `d3dcompiler_43.dll` 放到 mpv 便携目录
2. 确认 `find_mpv()` 能命中（项目会搜索 `mpv-portable/mpv.exe` 等路径）
3. 跑 `tauri dev` 打开视频，确认硬解/字幕/HDR 不回归

---

## 五、体积预期（已实测）

| 组成 | 全量构建 | 精简构建（实测） |
|---|---|---|
| mpv.exe | 123 MB | **45.3 MB** |
| d3dcompiler_43.dll | 4.4 MB | 4.4 MB |
| 主程序 exe | 4.7 MB | 4.7 MB |
| **安装包合计** | ~130 MB | **~54 MB** |

> 若想进一步压到 20–30MB，可评估（按收益排序）：
> 1. **砍 Vulkan 渲染链**（shaderc/spirv-cross/glslang/libplacebo/vulkan），只走 D3D11 —— 可省约 15–20MB，但损失 `gpu-next` 高级渲染（HDR 峰值、自定义 shader）
> 2. **去掉 hevc**（若 4K HEVC 非刚需）—— 可再省数 MB
> 3. 这些是白名单里的可选项，改动集中在 `mpv.cmake` 精简分支的 DEPENDS 和 meson 开关。
