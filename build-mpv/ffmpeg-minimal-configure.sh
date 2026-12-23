#!/usr/bin/env bash
# =============================================================================
# LUMEN Player — FFmpeg 白名单裁剪 configure（方案 B+）
# -----------------------------------------------------------------------------
# 目标：把 ffmpeg 侧从「全格式静态链接」压到最小可用集，只保留常见格式的
#       解码器 / 解封装器 / 解析器 / 协议 / 少量滤镜，供 mpv 静态链接。
#
# 用法（在 FFmpeg 源码根目录执行）：
#   bash <本脚本路径> [--cross-prefix=x86_64-w64-mingw32-]
#
# 关键原则：
#   1. --disable-everything 白名单起步，不写黑名单（黑名单易漏、维护成本高）
#   2. 播放器不需要 encoder/muxer，全部关闭（体积大头）
#   3. parser 必须与 decoder 成对开启，否则 TS/HLS 流播放失败
#   4. av1 只留 dav1d（软解最优），关闭 libaom_av1（重复投入）
# =============================================================================

set -euo pipefail

# ---- 交叉编译前缀（默认 x86_64 MinGW-w64）----
CROSS_PREFIX="x86_64-w64-mingw32-"
for arg in "$@"; do
  case "$arg" in
    --cross-prefix=*) CROSS_PREFIX="${arg#*=}" ;;
  esac
done

# ---- FFmpeg 组件清单（详见 format-whitelist.md）----
# 视频解码器
DECODERS_VIDEO="h264,hevc,mpeg4,mpeg2video,mpeg1video,vc1,wmv3,vp8,vp9,av1,mjpeg,png,webp,gif,rawvideo"
# 音频解码器
DECODERS_AUDIO="aac,aac_latm,mp3,mp2,ac3,eac3,flac,alac,opus,vorbis,wmav1,wmav2,wmapro,pcm_s16le,pcm_s24le,pcm_f32le,pcm_f64le,pcm_alaw,pcm_mulaw"
# 字幕解码器
DECODERS_SUB="ass,ssa,subrip,srt,webvtt,mov_text,dvdsub,hdmv_pgs_subtitle"

# 解封装器（容器）
DEMUXERS="mov,matroska,avi,flv,mpegts,mpegps,wav,mp3,flac,ogg,aac,asf,webm,image2,image2pipe,concat,rtsp,sdp,rtp,data,rawvideo,m4v"
# 解析器
PARSERS="h264,hevc,mpeg4video,mpegvideo,vp8,vp9,av1,aac,mpegaudio,ac3,flac,vorbis,opus"
# 协议
PROTOCOLS="file,http,https,tcp,udp,pipe,rtmp,rtp,rtsp,concat"
# 滤镜（仅 mpv 桥接真正会用到的）
FILTERS="scale,scale2ref,yadif,bwdif,aresample,format,copy,crop,trim,atrim,setpts,asetpts,fps,rotate,hflip,vflip,transpose,lut,null,anull"
# 比特流过滤器
BSFS="h264_mp4toannexb,hevc_mp4toannexb,aac_adtstoasc,extract_extradata,av1_metadata,vp9_superframe"

./configure \
  --cross-prefix="${CROSS_PREFIX}" \
  --arch=x86_64 \
  --target-os=mingw32 \
  --pkg-config-flags=--static \
  --enable-cross-compile \
  --enable-runtime-cpudetect \
  --enable-small \
  --disable-everything \
  --disable-programs \
  --disable-doc \
  --disable-debug \
  --disable-network \
  --disable-avdevice \
  --disable-postproc \
  --disable-autodetect \
  \
  --enable-decoder=${DECODERS_VIDEO} \
  --enable-decoder=${DECODERS_AUDIO} \
  --enable-decoder=${DECODERS_SUB} \
  --enable-decoder=libdav1d \
  --disable-decoder=libaom_av1 \
  \
  --enable-demuxer=${DEMUXERS} \
  --enable-parser=${PARSERS} \
  --enable-protocol=${PROTOCOLS} \
  --enable-filter=${FILTERS} \
  --enable-bsf=${BSFS} \
  \
  --enable-swscale \
  --enable-swresample \
  --enable-avcodec \
  --enable-avformat \
  --enable-avutil \
  --enable-avfilter \
  \
  --enable-libdav1d \
  --enable-libass \
  --enable-libfreetype \
  --enable-libharfbuzz \
  --enable-libfribidi \
  --enable-libfontconfig \
  --enable-openssl \
  \
  --enable-hwaccel=h264_d3d11va,hevc_d3d11va,vp9_d3d11va,av1_d3d11va \
  --enable-d3d11va \
  \
  --extra-cflags="-Os -ffunction-sections -fdata-sections" \
  --extra-ldflags="-Wl,--gc-sections"

echo ""
echo "=== FFmpeg configure 完成 ==="
echo "下一步：make -j\$(nproc) && make install"
