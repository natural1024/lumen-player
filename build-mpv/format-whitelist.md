# LUMEN Player — 解码格式白名单与裁剪编译说明（方案 B+）

> 目标：把 mpv 从 118 MB（官方全格式静态构建）压到 **20–25 MB**，只保留常见格式，实现「内置常见格式，秒开」。
> 配套脚本：`ffmpeg-minimal-configure.sh`（FFmpeg 白名单裁剪）、`mpv-minimal-build.sh`（mpv 精简构建）。

---

## 一、为什么这样做（而非「按需下载插件」）

mpv 的解码能力来自 FFmpeg 的 **libavcodec**。解码器（H.264/H.265/AV1/VP9…）不是独立的 `.dll` 插件，而是同一个 libavcodec 库里的代码块——要么整体静态链接进 mpv.exe（118 MB 的来源），要么整体动态链接成单个 avcodec dll。**不存在运行时按需下载单个解码器的产物**，因此「按需下载插件」不可行。

正确做法是**编译期裁剪**：用 `--disable-everything` 白名单起步，只编译常见格式的解码器，把冷门格式（数百种 Codec、ProRes、企业级格式等）和播放器不需要的编码器/封装器全部裁掉。

---

## 二、支持格式白名单（固化清单）

### 视频编解码（软解）

| 格式 | 解码器 | 说明 |
|---|---|---|
| H.264 / AVC | `h264` | 最常见，硬解走 D3D11VA |
| H.265 / HEVC | `hevc` | 4K 主力，硬解走 D3D11VA |
| MPEG-4 Part 2 | `mpeg4` | 老设备录制的 .avi/.mp4 |
| MPEG-2 / MPEG-1 | `mpeg2video` / `mpeg1video` | DVD、早期广播 |
| VC-1 / WMV3 | `vc1` / `wmv3` | 老 WMV |
| VP8 / VP9 | `vp8` / `vp9` | WebM 主力 |
| AV1 | `libdav1d` | 新一代编码，软解走 dav1d |
| MJPEG | `mjpeg` | 运动相机 / 早期相机 |
| PNG / WebP / GIF | `png` / `webp` / `gif` | 图片序列 / 动图 |
| 未压缩 | `rawvideo` | 兜底 |

### 音频编解码

| 格式 | 解码器 |
|---|---|
| AAC | `aac` / `aac_latm` |
| MP3 / MP2 | `mp3` / `mp2` |
| AC-3 / E-AC-3 | `ac3` / `eac3` |
| FLAC / ALAC | `flac` / `alac` |
| Opus / Vorbis | `opus` / `vorbis` |
| WMA v1/v2/Pro | `wmav1` / `wmav2` / `wmapro` |
| PCM (16/24/32/float) | `pcm_s16le` 等 |
| A-law / μ-law | `pcm_alaw` / `pcm_mulaw` |

### 容器 / 解封装

`mp4(mov)` · `mkv(matroska)` · `avi` · `flv` · `mpegts` · `mpegps` · `wav` · `mp3` · `flac` · `ogg` · `aac` · `asf` · `webm` · `image2`（图片序列）· `concat` · `rtsp/sdp/rtp`（流）

### 字幕

`ass/ssa` · `srt/subrip` · `webvtt` · `mov_text` · `dvdsub` · `pgs(hdmv_pgs_subtitle)`

---

## 三、明确不支持（裁剪掉）

- **所有编码器/封装器**（x264/x265/aom/svtav1/…）——播放器只需解码，不需要转码
- **冷门视频编码**：ProRes、DNxHD、VP6、Theora、AVS、各种企业级格式
- **冷门音频编码**：DTS、TrueHD、APE、WavPack、MLP、各种游戏音频
- **专业/广播协议**：SMB、SFTP、各类流媒体私有协议
- **光碟导航**：libdvdnav、libbluray、cdda

> 若用户播放上述格式，会提示「暂不支持该格式」。对外宣传口径从「200+ 格式」改为「内置常见格式」。

---

## 四、编译流程

### 前置环境

- **MSYS2**（MinGW64 或 CLANG64）+ `nasm` + `meson` + `ninja` + `cmake` + `git`
- 或直接 fork `shinchiro/mpv-winbuild-cmake`（推荐，CI 已配好交叉编译链）

### 步骤

```bash
# 1. 编译裁剪版 FFmpeg（先安装 dav1d / libass / harfbuzz 等依赖）
cd ffmpeg-source
bash ffmpeg-minimal-configure.sh
make -j$(nproc) && make install

# 2. 编译精简版 mpv
cd mpv-source
bash mpv-minimal-build.sh
```

### 体积优化三板斧

| 手段 | 收益 | 脚本内是否已含 |
|---|---|---|
| `--disable-everything` 白名单 | 最大（35→15 MB 量级） | ✅ |
| `--enable-small` + `-Os` | 约 20–30% | ✅ |
| `strip -s`（剥符号） | 官方构建 118 MB 的一半是符号 | ✅ |
| LTO + 段级 GC | 约 10–20% | ✅ |

---

## 五、回归测试清单

编译后必须逐个验证，缺哪个补对应 decoder/parser/demuxer：

| 样本 | 预期 |
|---|---|
| h264 / mp4 | 正常播放 |
| hevc / mkv | 正常播放（4K） |
| vp9 / webm | 正常播放 |
| av1 / mkv | 正常播放 |
| aac / m4a | 正常出声 |
| mp3 / flac | 正常出声 |
| ASS 字幕 | 正常渲染 |

常见失败对照：
- `avformat_open_input` 失败 → demuxer 未开
- 花屏 → pixel format 或 decoder/parser 缺失
- 没声音 → swresample 被误关，或 audio decoder 漏掉
- 静态链接后崩溃 → 先关 LTO 再试（`--enable-small` 与 LTO 偶有冲突）

---

## 六、体积预期

| 组成 | 完整构建 | 裁剪后 |
|---|---|---|
| FFmpeg 静态库 | ~40 MB | 8–15 MB |
| mpv 核心 | ~10 MB | 3–5 MB |
| 图形/字幕栈（libplacebo/libass） | 十几 MB | 数 MB |
| **mpv.exe 合计** | **118 MB** | **20–25 MB** |

> 此为估算区间，实际以编译产物为准。若进一步关闭 libplacebo、只走 d3d11 渲染路径，还可再降数 MB。
