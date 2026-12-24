import { useEffect, useRef, useState } from "react"
import { open } from "@tauri-apps/plugin-dialog"
import { listen } from "@tauri-apps/api/event"
import { TitleBar } from "./components/TitleBar"
import { PlayerStage } from "./components/PlayerStage"
import { Controls } from "./components/Controls"
import { Playlist } from "./components/Playlist"
import { ThemePanel } from "./components/ThemePanel"
import { ShortcutPanel } from "./components/ShortcutPanel"
import { BackgroundPanel } from "./components/BackgroundPanel"
import { usePlayer } from "./hooks/usePlayer"
import { useShortcuts } from "./hooks/useShortcuts"
import { useImmersive } from "./hooks/useImmersive"
import { api } from "./lib/tauri"
import { initTheme } from "./lib/theme"
import { toggleFullscreen, isFullscreen, minimize } from "./lib/window"
import type { MediaInfo, PlaylistItem, FolderItem, FolderVideo } from "./lib/types"

const VIDEO_FILTER = {
  name: "视频文件",
  extensions: ["mkv", "mp4", "avi", "mov", "m2ts", "ts", "webm", "flv", "wmv"],
}

export default function App() {
  const { state, currentPath, error, synthesized, openFile, togglePlay, stop, seek, seekBy, setVolume, setSpeed, adjustVolume } = usePlayer()
  const [playlist, setPlaylist] = useState<PlaylistItem[]>([])
  const [media, setMedia] = useState<MediaInfo | null>(null)
  const [folders, setFolders] = useState<FolderItem[]>([])
  const [folderVideos, setFolderVideos] = useState<Record<string, FolderVideo[]>>({})
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(new Set())
  const [showTheme, setShowTheme] = useState(false)
  const [showShortcuts, setShowShortcuts] = useState(false)
  const [showBackground, setShowBackground] = useState(false)
  const [fullscreen, setFullscreen] = useState(false)
  const [pip, setPip] = useState(false)

  const handleToggleFullscreen = async () => {
    const next = await toggleFullscreen()
    setFullscreen(next)
  }

  // 供键盘监听读取的最新全屏状态（避免 useEffect 闭包 stale）
  const fullscreenRef = useRef(fullscreen)
  useEffect(() => { fullscreenRef.current = fullscreen }, [fullscreen])

  const handleTogglePip = async () => {
    const next = !pip
    try {
      await api.setPip(next)
      setPip(next)
      // 进入画中画时最小化主窗口（市面通用：小窗继续播，主窗让位）
      if (next) {
        void minimize()
      }
    } catch (e) {
      console.error("pip failed:", e)
    }
  }

  // 监听原生「回到播放器」按钮点击：后端退出画中画后 emit 事件，同步前端 pip state
  useEffect(() => {
    let unlisten: (() => void) | undefined
    void listen("pip-exited", () => {
      setPip(false)
    }).then((fn) => { unlisten = fn }).catch(() => {})
    return () => { unlisten?.() }
  }, [])

  // 监听「用 LUMEN Player 打开视频文件」：后端 RunEvent::Opened 收到文件路径后
  // emit "open-file"，前端据此加载该视频（等价于点选列表项）。
  useEffect(() => {
    let unlisten: (() => void) | undefined
    void listen<string>("open-file", (event) => {
      const path = event.payload
      if (!path) return
      void (async () => {
        const info = await openFile(path)
        if (info) setMedia(info)
        await refreshPlaylist()
      })()
    }).then((fn) => { unlisten = fn }).catch(() => {})
    return () => { unlisten?.() }
  }, [openFile])

  // 沉浸模式：进入全屏即隐藏标题栏/列表，控制条 1s 无操作后淡出
  const uiVisible = useImmersive(fullscreen)

  // 手势 + 键盘快捷键 + 全局媒体键
  useShortcuts({
    onTogglePlay: () => void togglePlay(),
    onSeek: (s) => void seekBy(s),
    onVolume: (v) => void setVolume(v),
    onVolumeDelta: (d) => void adjustVolume(d),
    onToggleFullscreen: () => void handleToggleFullscreen(),
    volume: state.volume,
  })

  // 快捷键面板：`?` 呼出，ESC 或再按 `?` 关闭
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null
      if (t && (t.tagName === "TEXTAREA" || t.isContentEditable)) return
      if (t && t.tagName === "INPUT" && (t as HTMLInputElement).type !== "range") return
      if (e.key === "?") {
        e.preventDefault()
        setShowShortcuts((v) => !v)
      } else if (e.key === "Escape") {
        // 优先退出全屏；否则关闭快捷键面板
        if (fullscreenRef.current) {
          e.preventDefault()
          void handleToggleFullscreen()
        } else {
          setShowShortcuts(false)
        }
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [])

  const refreshPlaylist = async () => {
    try { setPlaylist(await api.listPlaylist()) } catch { /* 浏览器预览模式忽略 */ }
  }

  const refreshFolders = async () => {
    try { setFolders(await api.listFolders()) } catch { /* 浏览器预览模式忽略 */ }
  }

  useEffect(() => {
    initTheme()
    void refreshPlaylist()
    void refreshFolders()
    // T0.3: signal the backend that the React app has finished its first
    // render, marking the "interactive" cold-start milestone.
    void api.appReady().catch(() => {})
    // 兜底同步全屏状态（如通过标题栏按钮或系统方式进入全屏）
    void isFullscreen().then(setFullscreen).catch(() => {})
  }, [])

  // 「用 LUMEN Player 打开视频文件」：视频宿主窗口（mpv）就绪后，拉取启动时
  // 从命令行解析出的待打开路径并加载。必须在 synthesized 之后，因为 open_file
  // 依赖 video_host_hwnd 已创建。
  const openPathHandledRef = useRef(false)
  useEffect(() => {
    if (!synthesized || openPathHandledRef.current) return
    openPathHandledRef.current = true
    void (async () => {
      const path = await api.takeOpenPath().catch(() => null)
      if (path) {
        const info = await openFile(path)
        if (info) setMedia(info)
        await refreshPlaylist()
      }
    })()
  }, [synthesized, openFile])

  const handleOpen = async () => {
    try {
      const selected = await open({ multiple: false, filters: [VIDEO_FILTER] })
      if (typeof selected === "string") {
        const info = await openFile(selected)
        if (info) setMedia(info)
        await refreshPlaylist()
      }
    } catch (e) {
      console.error("open file failed:", e)
    }
  }

  const handleSelect = async (item: PlaylistItem) => {
    const info = await openFile(item.path)
    if (info) setMedia(info)
  }

  const handleRemove = async (id: string) => {
    try {
      await api.removeFromPlaylist(id)
      await refreshPlaylist()
    } catch (e) {
      console.error("remove playlist item failed:", e)
    }
  }

  const handleClear = async () => {
    try {
      await api.clearPlaylist()
      await refreshPlaylist()
    } catch (e) {
      console.error("clear playlist failed:", e)
    }
  }

  const handleAddFolder = async () => {
    try {
      const selected = await open({ directory: true, multiple: false })
      if (typeof selected === "string") {
        await api.addFolder(selected)
        await refreshFolders()
      }
    } catch (e) {
      console.error("add folder failed:", e)
    }
  }

  const handleRemoveFolder = async (id: string) => {
    try {
      await api.removeFolder(id)
      setFolderVideos((prev) => {
        const next = { ...prev }
        delete next[id]
        return next
      })
      await refreshFolders()
    } catch (e) {
      console.error("remove folder failed:", e)
    }
  }

  const handleToggleFolder = async (id: string) => {
    const alreadyExpanded = expandedFolders.has(id)
    if (alreadyExpanded) {
      setExpandedFolders((prev) => {
        const next = new Set(prev)
        next.delete(id)
        return next
      })
    } else {
      // 展开时懒加载视频列表
      setExpandedFolders((prev) => new Set(prev).add(id))
      try {
        const vids = await api.listFolderVideos(id)
        setFolderVideos((prev) => ({ ...prev, [id]: vids }))
      } catch (e) {
        console.error("list folder videos failed:", e)
      }
    }
  }

  const handlePlayPath = async (path: string) => {
    const info = await openFile(path)
    if (info) setMedia(info)
    await refreshPlaylist()
  }

  // 自动连播（通用顺序播放逻辑）：
  // 用 mpv 的 eof_reached 属性精确检测「自然播放到结尾」，而非时间逼近，
  // 避免 seek 到结尾附近误触发。eof_reached 从 false→true 的上升沿触发一次，
  // 播放下一条；已是列表最后一条则停止（不循环）。换视频后 eof_reached 复位，
  // 边沿检测自然重置。
  const prevEofRef = useRef(false)
  useEffect(() => {
    const eof = state.eof_reached
    // 上升沿：上一帧未结束、这一帧已结束
    if (!eof || prevEofRef.current) {
      prevEofRef.current = eof
      return
    }
    prevEofRef.current = eof

    const current = currentPath
    if (!current) return

    const idx = playlist.findIndex((it) => it.path === current)
    // 有下一条 → 顺序播放；已是最后一条（或找不到）→ 停止，不循环
    if (idx >= 0 && idx + 1 < playlist.length) {
      const next = playlist[idx + 1]
      void handlePlayPath(next.path)
    }
  }, [state.eof_reached, currentPath, playlist])

  return (
    <div className={`app-shell${fullscreen ? " fullscreen" : ""}${fullscreen && !uiVisible ? " hide-controls" : ""}`}>
      <TitleBar
        title={media?.title ?? "LUMEN Player"}
        onToggleFullscreen={() => void handleToggleFullscreen()}
        onOpenTheme={() => setShowTheme((v) => !v)}
        onOpenShortcuts={() => setShowShortcuts((v) => !v)}
        onOpenBackground={() => setShowBackground((v) => !v)}
      />
      <div className="workspace">
        <Playlist
          items={playlist}
          activeId={currentPath || null}
          folders={folders}
          folderVideos={folderVideos}
          expandedFolders={expandedFolders}
          onSelect={(item) => void handleSelect(item)}
          onPlayPath={(path) => void handlePlayPath(path)}
          onRemove={(id) => void handleRemove(id)}
          onClear={() => void handleClear()}
          onAddFolder={() => void handleAddFolder()}
          onRemoveFolder={(id) => void handleRemoveFolder(id)}
          onToggleFolder={(id) => void handleToggleFolder(id)}
          onOpenFile={() => void handleOpen()}
        />
        <main className="viewer">
          <PlayerStage
            media={media}
            state={state}
            synthesized={synthesized}
            loading={state.status === "idle" && media !== null}
            fullscreen={fullscreen}
            pip={pip}
            onToggle={() => void togglePlay()}
            onToggleFullscreen={() => void handleToggleFullscreen()}
            onWheelVolume={(d) => void adjustVolume(d)}
            onOpenFile={() => void handleOpen()}
          />
          {error && <div className="notice">{error}</div>}
          {showTheme && <ThemePanel onClose={() => setShowTheme(false)} />}
          {showBackground && <BackgroundPanel onClose={() => setShowBackground(false)} />}
          {media !== null && state.status !== "stopped" && (
            <Controls state={state} onToggle={() => void togglePlay()} onSeek={(s) => void seek(s)} onVolume={(v) => void setVolume(v)} onStop={() => void stop()} onToggleFullscreen={() => void handleToggleFullscreen()} onTogglePip={() => void handleTogglePip()} onSpeed={(s) => void setSpeed(s)} />
          )}
        </main>
      </div>
      {showShortcuts && <ShortcutPanel onClose={() => setShowShortcuts(false)} />}
    </div>
  )
}
