import { useCallback, useEffect, useRef, useState } from "react"
import { api } from "../lib/tauri"
import { defaultPlaybackState, type PlaybackState } from "../lib/types"

export function usePlayer() {
  const [state, setState] = useState<PlaybackState>(defaultPlaybackState)
  const [currentPath, setCurrentPath] = useState<string>("")
  const [error, setError] = useState<string>("")
  const [synthesized, setSynthesized] = useState(false)
  const pollRef = useRef<number | null>(null)
  // Per-instance guard: prevents this component instance from firing
  // startSynthesis() more than once. The backend is also idempotent, but this
  // avoids a redundant IPC round-trip. (A module-level flag would leak across
  // mounts and, combined with StrictMode, leave `synthesized` stuck false.)
  const synthStartedRef = useRef(false)
  // 进度保存：用 ref 追踪最新路径/进度，供定时器读取（避免 stale closure）。
  const progressRef = useRef({ path: "", position: 0, duration: 0 })
  progressRef.current = { path: currentPath, position: state.position, duration: state.duration }

  const sync = useCallback(async () => {
    try {
      const next = await api.getState()
      setState(next)
      setError("")
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
    }
  }, [])

  // P0.1: start video synthesis once on mount, then keep the embedded mpv
  // surface sized to the window.
  useEffect(() => {
    let disposed = false
    void (async () => {
      if (synthStartedRef.current) return
      synthStartedRef.current = true
      try {
        const hwnd = await api.startSynthesis()
        if (!disposed) setSynthesized(hwnd > 0)
      } catch (e) {
        synthStartedRef.current = false // allow a later retry on real failure
        if (!disposed) setError(e instanceof Error ? e.message : String(e))
      }
    })()
    const onResize = () => { void api.syncVideoSize().catch(() => {}) }
    window.addEventListener("resize", onResize)
    return () => {
      disposed = true
      window.removeEventListener("resize", onResize)
    }
  }, [])

  useEffect(() => {
    void sync()
    // Poll at 1s instead of 250ms: each poll issues 4 mpv property queries,
    // and a shorter interval just hammers the mpv IPC thread for no visual
    // gain (progress bars don't need sub-second updates).
    pollRef.current = window.setInterval(() => void sync(), 1000)
    return () => {
      if (pollRef.current !== null) window.clearInterval(pollRef.current)
    }
  }, [sync])

  // 每 5s 保存一次当前播放进度，供下次续播（市面播放器通用：定时落盘）。
  useEffect(() => {
    const save = () => {
      const { path, position, duration } = progressRef.current
      // 只在有内容且未播完时保存，避免把「看完」误存为需续播的进度
      if (!path || position <= 0 || duration <= 0 || position >= duration - 1) return
      void api.saveWatchProgress(path, position).catch(() => {})
    }
    const id = window.setInterval(save, 5000)
    // 组件卸载时兜底保存一次
    return () => {
      window.clearInterval(id)
      save()
    }
  }, [])

  const openFile = useCallback(async (path: string) => {
    try {
      // 切换视频前，先保存当前视频的最后进度（市面播放器通用：切走即落盘）。
      // 否则若切换快于 5s 定时器，旧视频进度会丢失。
      const prev = progressRef.current
      if (prev.path && prev.path !== path && prev.position > 0 && prev.duration > 0 && prev.position < prev.duration - 1) {
        void api.saveWatchProgress(prev.path, prev.position).catch(() => {})
      }
      const info = await api.openFile(path)
      setCurrentPath(info.path)
      await sync()
      return info
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e))
      return null
    }
  }, [sync])

  const togglePlay = useCallback(async () => {
    try { await api.togglePlay(); await sync() } catch (e) { setError(String(e)) }
  }, [sync])

  // 停止播放：中断当前视频，退出播放状态
  const stop = useCallback(async () => {
    try { await api.stop(); await sync() } catch (e) { setError(String(e)) }
  }, [sync])

  const seek = useCallback(async (seconds: number) => {
    try { await api.seek(seconds); await sync() } catch (e) { setError(String(e)) }
  }, [sync])

  // 相对 seek（快捷键 ←/→ 用），基于后端当前进度，摆脱前端 position 状态依赖
  const seekBy = useCallback(async (delta: number) => {
    try { await api.seekBy(delta); await sync() } catch (e) { setError(String(e)) }
  }, [sync])

  const setVolume = useCallback(async (volume: number) => {
    try { await api.setVolume(volume); await sync() } catch (e) { setError(String(e)) }
  }, [sync])

  const setSpeed = useCallback(async (speed: number) => {
    try { await api.setSpeed(speed); await sync() } catch (e) { setError(String(e)) }
  }, [sync])

  // 相对音量调整（用于快捷键/滚轮），基于当前 state 计算并夹在 0–100。
  const adjustVolume = useCallback(async (delta: number) => {
    try {
      const cur = state.volume
      const next = Math.max(0, Math.min(100, cur + delta))
      await api.setVolume(next)
      await sync()
    } catch (e) { setError(String(e)) }
  }, [state.volume, sync])

  return { state, currentPath, error, synthesized, openFile, togglePlay, stop, seek, seekBy, setVolume, setSpeed, adjustVolume, sync }
}
