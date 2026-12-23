# mpv 精简编译（方案 B+）问题排查记录

> 记录时间：2026-12-23
> 结果：✅ 编译成功，mpv.exe 从 123MB 降至 45.3MB（降幅 63%）

## 一、背景

方案 B+ 目标：通过编译期白名单裁剪 FFmpeg + 精简 mpv 依赖，把官方 123MB 的 mpv.exe 压到 20–25MB，实现安装包瘦身。

技术路线：fork `shinchiro/mpv-winbuild-cmake`，新增 `FFMPEG_MINIMAL` / `MPV_MINIMAL` 两个 CMake 选项，配合 `.github/workflows/mpv_minimal.yml` 云端编译。

## 二、问题与排查（共 4 个连环 bug）

云端编译反复失败，日志被 GitHub Actions 截断，多次靠猜走了弯路。最终通过**下载 `*-logs.zip` 逐包翻 err.log/out.log** 定位到全部根因。

### Bug 1：`ninja update` 触发 `.git/index.lock` 竞态

- **现象**：`libudfread` 报 `fatal: Unable to create .git/index.lock: File exists`
- **根因**：`force-update` 步骤 `INDEPENDENT TRUE`，`ninja update` 并行对所有包 `git fetch`，多包共享 `.git` 索引争抢锁。
- **修复**：workflow 删除 `ninja update`。理由：`--fresh` 全新 clone，源码已是最新，update 纯属多余风险点。
- **提交**：`c3afdaf`

### Bug 2：CMake 多 flag 单引号被序列化拆乱

- **现象**：ffmpeg configure `Command failed: 1`，日志吞掉真实报错。
- **根因**：`--extra-cflags='-Os -ffunction-sections ...'` 把空格分隔的多个 flag 塞进一个带单引号参数，CMake ExternalProject 序列化 CONFIGURE_COMMAND 时引号/空格被拆乱。
- **修复**：每个 flag 拆成独立参数（ffmpeg 用重复 `--extra-cflags=`，mpv 用重复 `-Dc_args=`）。
- **提交**：`c2157c3`

### Bug 3：`--disable-postproc` 是根本不存在的选项

- **现象**：ffmpeg configure 持续 `Command failed: 1`。
- **根因**：`--disable-postproc` 是**过时选项**，ffmpeg 早已移除 libpostproc（configure 脚本里 grep 零匹配）。configure 收到未知选项直接 `die_unknown` → exit 1。真正报错 `Unknown option "--disable-postproc"` 被 CI 日志截断掩盖。
- **修复**：删除 `--disable-postproc`。本地 clone ffmpeg 源码用 bash 真实跑 configure 复现确认，去掉后白名单全部参数解析通过。
- **提交**：`42d893d`

### Bug 4：OpenSSL 的 brotli 编码器依赖导致 curl.exe 链接失败（最终根因）

- **现象**：ffmpeg configure 已成功（out.log 有完整 `Enabled filters/bsfs` + `License`），失败转移到 `curl.exe` 链接：
  ```
  FAILED: src/curl.exe
  undefined reference to `BrotliEncoderCreateInstance'
  undefined reference to `BrotliEncoderDestroyInstance'
  ...（十几个 BrotliEncoder* 符号）
  ```
- **根因链**：
  1. OpenSSL 编译开 `enable-brotli` → `libcrypto.a` 里 `c_brotli.o` 引用 **brotli 编码器**（`BrotliEncoder*`）
  2. curl 只链接 **brotli 解码器**（`brotlidec`+`brotlicommon`，curl 只需解 `Content-Encoding: br`），**漏掉编码器 `brotlienc`**
  3. `CMAKE_C_FLAGS` 里的 `-lbrotlienc` 落在链接命令**最前面**，静态链接器从左到右处理时，还没遇到引用它的 `libcrypto.a`（在末尾）就被**整库丢弃**
  4. → `libcrypto.a` 里的 `BrotliEncoder*` 找不到定义
- **为何原版能过**：原版 curl 还有 nghttp2/nghttp3 等库，符号引用恰好"锚定"住 brotlienc 没被丢弃；精简掉 HTTP/3 后脆弱平衡被打破。
- **修复**：精简模式下 `openssl.cmake` 去掉 `enable-brotli`、`curl.cmake` 关 `CURL_BROTLI=OFF`，二者 DEPENDS/C_FLAGS 同步移除 brotli。本地视频 + http/https 播放无需 HTTP 压缩。
- **提交**：`2ce5d19`

### 附带发现：ngtcp2（HTTP/3）缺 QUIC 符号

- **现象**：`ngtcp2` configure 报 `Unable to build OpenSSL backend due to lack of QUIC support`
- **根因**：ngtcp2 是 HTTP/3 协议库，需 OpenSSL 3.2+ 的 QUIC API；shinchiro 的 OpenSSL 未开 QUIC。
- **修复**：精简模式 curl 砍掉 ngtcp2/nghttp3 依赖 + `USE_NGHTTP3/USE_NGTCP2` 关。mpv 精简只需 http/https，无需 HTTP/3。
- **提交**：`7748800`

## 三、最终结果

| 指标 | 原版 | 精简版 | 降幅 |
|---|---|---|---|
| mpv.exe | 123MB | **45.3MB** | **63%** |
| d3dcompiler_43.dll | 4.4MB | 4.4MB | — |
| 7z 压缩包 | ~33MB | **13.55MB** | 59% |
| 解压总大小 | ~127MB | **~52MB** | 59% |

**说明**：45.3MB 高于最初预估的 20–25MB，原因是精简分支**保留了 Vulkan/GPU 渲染链**（shaderc、spirv-cross、libplacebo、glslang、vulkan），这部分是 mpv 的 `gpu-next` 渲染器必需，未裁剪。若要进一步压体积，可评估砍掉 Vulkan 用纯 D3D11（但会损失 `gpu-next` 高级渲染）。

## 四、方法论沉淀（下次少走弯路）

1. **GitHub Actions 日志会截断 `Command failed` 的真实报错**，务必下载 `*-logs.zip`，逐个翻 `*-configure-err.log` / `*-build-out.log`。
2. **定位失败包的顺序**：先看哪个包的 err.log **非空**（err.log 写 warning 是正常，要区分），再看 build-out.log 里的 `FAILED:` 和 `undefined reference`。
3. **CMake ExternalProject 的 CONFIGURE_COMMAND 不要用单引号包裹多 flag**，每个 flag 独立成参。
4. **裁剪依赖要追到「根」**：砍 HTTP/3 会连锁暴露 brotli 编码器依赖问题，静态链接的库顺序很脆弱，改依赖必须全局核查。
5. **本地可复现 configure**：ffmpeg configure 是 POSIX shell 脚本，无 gcc 也能跑到「依赖检查」阶段，能快速验证参数是否合法（`Unknown option` 会直接暴露）。
