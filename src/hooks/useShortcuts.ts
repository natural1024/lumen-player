import { useEffect, useRef } from "react"
import { register, unregister } from "@tauri-apps/plugin-global-shortcut"

interface ShortcutDeps {
  onTogglePlay: () => void
  onSeek: (seconds: number) => void
  onVolume: (volume: number) => void
  /** 相对音量调整，如 +5 / -5 */
  onVolumeDelta: (delta: number) => void
  /** 当前音量（用于滚轮微调） */
  volume: number
  /** 全屏切换（由调用方同步 React fullscreen 状态） */
  onToggleFullscreen?: () => void
}

/**
 * 手势 + 键盘快捷键 + 全局热键。
 *
 * - 键盘：空格 播放/暂停，←/→ seek ±5s，↑/↓ 音量 ±5，F 全屏
 * - 全局热键（应用失焦也生效）：MediaPlayPause / MediaStop 等媒体键
 * - 滚轮调音量由调用方绑定到 stage 区域（避免全局吞滚轮）
 *
 * 用 ref 保存最新 deps，避免 stale closure 导致左右键 seek 用旧 position。
 */
export function useShortcuts(deps: ShortcutDeps) {
  const depsRef = useRef(deps)
  depsRef.current = deps

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // 输入框聚焦时不拦截；但 range 滑块（进度条/音量条）点击后会持有焦点，
      // 若一并拦截会导致点击进度条后左右键失灵 —— 故只放行文本类输入框。
      const t = e.target as HTMLElement | null
      if (t && (t.tagName === "TEXTAREA" || t.isContentEditable)) return
      if (t && t.tagName === "INPUT" && (t as HTMLInputElement).type !== "range") return

      const d = depsRef.current
      switch (e.key) {
        case " ":
          e.preventDefault()
          d.onTogglePlay()
          break
        case "ArrowLeft":
          e.preventDefault()
          d.onSeek(-5)
          break
        case "ArrowRight":
          e.preventDefault()
          d.onSeek(5)
          break
        case "ArrowUp":
          e.preventDefault()
          d.onVolumeDelta(5)
          break
        case "ArrowDown":
          e.preventDefault()
          d.onVolumeDelta(-5)
          break
        case "f":
        case "F":
          e.preventDefault()
          d.onToggleFullscreen?.()
          break
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [])

  // 全局媒体键（应用失焦也生效）
  useEffect(() => {
    const SHORTCUT = "MediaPlayPause"
    const setup = async () => {
      try {
        await register(SHORTCUT, (event) => {
          if (event.state === "Pressed") depsRef.current.onTogglePlay()
        })
      } catch {
        /* 媒体键注册失败（如已被占用）静默忽略 */
      }
    }
    void setup()
    return () => {
      void unregister(SHORTCUT).catch(() => {})
    }
  }, [])
}
