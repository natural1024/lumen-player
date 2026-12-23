import { getCurrentWindow } from "@tauri-apps/api/window"
import { useEffect, useRef, useState } from "react"
import { createPortal } from "react-dom"
import { PlayIcon, FullscreenIcon, CloseIcon, GearIcon } from "../lib/pixel-icons"

interface Props {
  title: string
  onToggleFullscreen?: () => void
  onOpenTheme?: () => void
  onOpenShortcuts?: () => void
  onOpenBackground?: () => void
}

export function TitleBar({ title, onToggleFullscreen, onOpenTheme, onOpenShortcuts, onOpenBackground }: Props) {
  const [maximized, setMaximized] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)
  const [menuPos, setMenuPos] = useState({ top: 0, right: 0 })
  const wrapRef = useRef<HTMLDivElement>(null)
  const win = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window ? getCurrentWindow() : null

  const toggleMaximize = async () => {
    if (!win) return
    await win.toggleMaximize()
    setMaximized((v) => !v)
  }

  const toggleMenu = () => {
    const next = !menuOpen
    if (next && wrapRef.current) {
      const r = wrapRef.current.getBoundingClientRect()
      setMenuPos({ top: r.bottom + 4, right: window.innerWidth - r.right })
    }
    setMenuOpen(next)
  }

  // 点击菜单外关闭
  useEffect(() => {
    if (!menuOpen) return
    const onDoc = (e: MouseEvent) => {
      const t = e.target as Node
      // 菜单用 Portal 渲染到 body，需同时判断按钮区和菜单本身
      if (wrapRef.current?.contains(t)) return
      const menu = document.querySelector(".settings-menu")
      if (menu && menu.contains(t)) return
      setMenuOpen(false)
    }
    document.addEventListener("mousedown", onDoc)
    return () => document.removeEventListener("mousedown", onDoc)
  }, [menuOpen])

  const menu = menuOpen ? (
    <div className="settings-menu" style={{ top: menuPos.top, right: menuPos.right }}>
      <button className="settings-item px-font" onClick={() => { setMenuOpen(false); onOpenTheme?.() }}>主题</button>
      <button className="settings-item px-font" onClick={() => { setMenuOpen(false); onOpenBackground?.() }}>修改背景图</button>
      <button className="settings-item px-font" onClick={() => { setMenuOpen(false); onOpenShortcuts?.() }}>快捷键</button>
    </div>
  ) : null

  return (
    <div className="titlebar pixel-panel" data-tauri-drag-region>
      <div className="brand" data-tauri-drag-region>
        <span className="brand-mark" data-tauri-drag-region><PlayIcon size={10} className="px-icon" /></span>
        <span data-tauri-drag-region>LUMEN</span>
      </div>
      <div className="title px-font" data-tauri-drag-region>{title}</div>
      <div className="win-actions">
        <div className="settings-menu-wrap" ref={wrapRef}>
          <button
            className="px-btn"
            aria-label="设置"
            title="设置"
            onClick={toggleMenu}
          >
            <GearIcon size={14} className="px-icon" />
          </button>
        </div>
        <button className="px-btn" aria-label="最小化" onClick={() => void win?.minimize()}>─</button>
        <button className="px-btn" aria-label="最大化" onClick={() => void toggleMaximize()}>{maximized ? "❐" : "□"}</button>
        {onToggleFullscreen && (
          <button className="px-btn" aria-label="全屏" onClick={onToggleFullscreen}>
            <FullscreenIcon size={12} className="px-icon" />
          </button>
        )}
        <button className="px-btn close" aria-label="关闭" onClick={() => void win?.close()}>
          <CloseIcon size={12} className="px-icon" />
        </button>
      </div>
      {menu && createPortal(menu, document.body)}
    </div>
  )
}
