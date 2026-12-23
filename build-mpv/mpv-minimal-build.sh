#!/usr/bin/env bash
# =============================================================================
# LUMEN Player — mpv 精简构建脚本（方案 B+）
# -----------------------------------------------------------------------------
# 在 FFmpeg 白名单裁剪完成后，用 meson 构建精简 mpv.exe：
#   - 关闭 lua/javascript/libarchive/dvdnav/bluray 等播放器不需要的模块
#   - 关闭 cplayer 之外的额外产物，仅保留 mpv.exe
#   - strip + LTO + 段级 GC 压体积
#
# 用法（在 mpv 源码根目录执行）：
#   bash <本脚本路径> --build-dir=build
# =============================================================================

set -euo pipefail

BUILD_DIR="build-minimal"
for arg in "$@"; do
  case "$arg" in
    --build-dir=*) BUILD_DIR="${arg#*=}" ;;
  esac
done

meson setup "${BUILD_DIR}" \
  --buildtype=release \
  -Db_lto=true \
  -Ddefault_library=static \
  -Dprefer_static=true \
  -Dcplayer=true \
  -Dlibmpv=false \
  -Dlua=disabled \
  -Djavascript=disabled \
  -Dlibarchive=disabled \
  -Dlibbluray=disabled \
  -Ddvdnav=disabled \
  -Dcdda=disabled \
  -Duchardet=disabled \
  -Dvapoursynth=disabled \
  -Dtests=false \
  -Dc_link_args="-ffunction-sections -fdata-sections" \
  -Dcpp_link_args="-ffunction-sections -fdata-sections" \
  -Db_lundef=true

meson compile -C "${BUILD_DIR}"

# 剥离符号与调试信息（mpv 官方构建 118MB 的一半来源是符号）
x86_64-w64-mingw32-strip -s "${BUILD_DIR}/mpv.exe" 2>/dev/null \
  || strip -s "${BUILD_DIR}/mpv.exe"

echo ""
echo "=== mpv 精简构建完成 ==="
echo "产物：${BUILD_DIR}/mpv.exe"
echo "体积：$(du -h "${BUILD_DIR}/mpv.exe" | cut -f1)"
