import { useEffect, useRef, useState } from "react"

const HIDE_DELAY_MS = 1000

/**
 * 全屏沉浸：进入全屏即隐藏标题栏/播放列表，仅保留播放区 + 控制条；
 * 控制条显示 HIDE_DELAY_MS 后淡出。鼠标移动/按键重新唤起，静止 HIDE_DELAY_MS 后再淡出。
 */
export function useImmersive(fullscreen: boolean) {
  const [uiVisible, setUiVisible] = useState(true)
  const timerRef = useRef<number | null>(null)

  const clearTimer = () => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current)
      timerRef.current = null
    }
  }

  const poke = () => {
    setUiVisible(true)
    clearTimer()
    if (fullscreen) {
      timerRef.current = window.setTimeout(() => setUiVisible(false), HIDE_DELAY_MS)
    }
  }

  // 进入/退出全屏时重置
  useEffect(() => {
    if (fullscreen) {
      poke()
    } else {
      clearTimer()
      setUiVisible(true)
    }
    return clearTimer
  }, [fullscreen])

  useEffect(() => {
    window.addEventListener("mousemove", poke)
    window.addEventListener("keydown", poke)
    window.addEventListener("mousedown", poke)
    return () => {
      window.removeEventListener("mousemove", poke)
      window.removeEventListener("keydown", poke)
      window.removeEventListener("mousedown", poke)
    }
  }, [fullscreen])

  return uiVisible
}
