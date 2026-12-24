import { useEffect, useRef } from "react"
import type { MediaInfo, PlaybackState } from "../lib/types"
import { api } from "../lib/tauri"
import { useBackground } from "../lib/background"
import { PlayIcon } from "../lib/pixel-icons"
import { LoadingPixel } from "./LoadingPixel"
import remWatercolor from "../assets/rem-watercolor.avif"

interface Props {
  media: MediaInfo | null
  state: PlaybackState
  synthesized: boolean
  loading: boolean
  fullscreen: boolean
  pip: boolean
  onToggle: () => void
  onToggleFullscreen: () => void
  onWheelVolume: (delta: number) => void
  onOpenFile: () => void
}

export function PlayerStage({ media, state, synthesized, loading, fullscreen, pip, onToggle, onToggleFullscreen, onWheelVolume, onOpenFile }: Props) {
  const surfaceRef = useRef<HTMLDivElement>(null)
  const customBg = useBackground((s) => s.custom)

  useEffect(() => {
    surfaceRef.current?.setAttribute("data-mpv-surface", "1")
  }, [])

  // P0.1: once the mpv surface is embedded, measure this `.stage` element's
  // physical-pixel rect (CSS px × devicePixelRatio, relative to the window's
  // client area) and tell the backend to move/resize the video child window to
  // match. This aligns the video exactly with the stage instead of covering
  // the playlist / titlebar / controls.
  useEffect(() => {
    if (!synthesized) return
    const el = surfaceRef.current
    if (!el) return

    // Remember the last reported rect so we only push changes to the backend
    // when the video window actually needs to move/resize. ResizeObserver and
    // window resize can fire many times per frame (or oscillate with the
    // backend MoveWindow), which would otherwise spam set_video_rect and cause
    // visible flicker.
    let last = { x: 0, y: 0, w: 0, h: 0 }
    // 全屏时 titlebar/playlist 均隐藏，`.stage` 覆盖整个窗口 client 区。
    // 直接推送全窗口物理像素 rect，绕开全屏动画中间态导致的测量竞态
    // （否则快速切换全屏时，ResizeObserver 用过渡中的过期 rect 把视频窗口
    //  钉在旧尺寸，露出左侧/顶部透明区域）。
    const measure = () => {
      const dpr = window.devicePixelRatio || 1
      if (fullscreen) {
        return {
          x: 0,
          y: 0,
          w: Math.round(window.innerWidth * dpr),
          h: Math.round(window.innerHeight * dpr),
        }
      }
      const r = el.getBoundingClientRect()
      return {
        x: Math.round(r.left * dpr),
        y: Math.round(r.top * dpr),
        w: Math.round(r.width * dpr),
        h: Math.round(r.height * dpr),
      }
    }

    const report = () => {
      const m = measure()
      if (m.x === last.x && m.y === last.y && m.w === last.w && m.h === last.h) return
      last = m
      void api.setVideoRect(m.x, m.y, m.w, m.h).catch(() => {})
    }

    report()
    const ro = new ResizeObserver(() => report())
    ro.observe(el)
    window.addEventListener("resize", report)
    // 全屏切换完成后（动画/布局稳定）用 rAF 补偿一次，确保最终 rect 正确。
    let raf = 0
    const schedule = () => {
      window.cancelAnimationFrame(raf)
      raf = window.requestAnimationFrame(report)
    }
    window.addEventListener("resize", schedule)
    return () => {
      ro.disconnect()
      window.removeEventListener("resize", report)
      window.removeEventListener("resize", schedule)
      window.cancelAnimationFrame(raf)
    }
  }, [synthesized, fullscreen])

  // 退出画中画后，后端会把视频子窗口「铺满整个主窗口客户区」，覆盖侧栏/
  // 标题栏/控制栏。这里在 pip 恢复为 false 时，用 rAF 延迟（等主窗口还原、
  // 布局稳定）强制重新测量并推送 .stage 的精确 rect，把视频窗口拉回播放区域。
  useEffect(() => {
    if (!synthesized || pip) return
    const el = surfaceRef.current
    if (!el) return
    let raf = 0
    const reapply = () => {
      const dpr = window.devicePixelRatio || 1
      const r = el.getBoundingClientRect()
      const x = Math.round(r.left * dpr)
      const y = Math.round(r.top * dpr)
      const w = Math.round(r.width * dpr)
      const h = Math.round(r.height * dpr)
      void api.setVideoRect(x, y, w, h).catch(() => {})
    }
    raf = window.requestAnimationFrame(() => {
      reapply()
      // 再补一帧，兜底主窗口还原动画/DPI 变化导致的测量偏差
      raf = window.requestAnimationFrame(reapply)
    })
    return () => window.cancelAnimationFrame(raf)
  }, [synthesized, pip])

  return (
    <div
      className={`stage${synthesized ? " synthesized" : ""}`}
      ref={surfaceRef}
      onDoubleClick={onToggleFullscreen}
      onWheel={(e) => {
        // 滚轮调音量：向下滚减小、向上滚增大
        const delta = e.deltaY < 0 ? 5 : -5
        onWheelVolume(delta)
      }}
    >
      {/* 蕾姆背景：idle/stopped 无画面时显示；画中画激活时（视频在浮窗，主窗
          播放区域为空）也强制显示背景图，避免还原主窗后透出透明底色 */}
      {(state.status === "idle" || state.status === "stopped" || pip) && (
        <div className="stage-rem-bg" aria-hidden>
          <img src={customBg ?? remWatercolor} alt="" draggable={false} />
        </div>
      )}
      {!synthesized && (
        <div className="stage-placeholder px-field">
          <div className="glyph">✦</div>
          {loading ? (
            <LoadingPixel />
          ) : (
            <>
              <p>{media ? media.title : "拖入视频文件开始播放"}</p>
              <small>{media ? `${media.width} × ${media.height} · ${media.codec}` : "支持 MKV / MP4 / M2TS / AVI 等 200+ 格式"}</small>
            </>
          )}
        </div>
      )}
      {(media === null || state.status === "stopped") && (
        <button className="big-play px-btn open-file-btn" onClick={onOpenFile} aria-label="打开文件">
          <span className="open-file-label px-font">打开文件</span>
        </button>
      )}
      {media !== null && state.status !== "playing" && state.status !== "stopped" && (
        <button className="big-play px-btn" onClick={onToggle} aria-label="播放">
          <PlayIcon size={28} className="px-icon" />
        </button>
      )}
    </div>
  )
}
