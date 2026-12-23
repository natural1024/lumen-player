import { useEffect, useRef, useState } from "react"
import type { PlaylistItem, FolderItem, FolderVideo } from "../lib/types"
import { formatTime } from "../lib/format"
import { CloseIcon, PlayIcon } from "../lib/pixel-icons"

interface Props {
  items: PlaylistItem[]
  activeId: string | null
  folders: FolderItem[]
  folderVideos: Record<string, FolderVideo[]>
  expandedFolders: Set<string>
  onSelect: (item: PlaylistItem) => void
  onPlayPath: (path: string) => void
  onRemove: (id: string) => void
  onClear: () => void
  onAddFolder: () => void
  onRemoveFolder: (id: string) => void
  onToggleFolder: (id: string) => void
  onOpenFile: () => void
}

export function Playlist({
  items, activeId, folders, folderVideos, expandedFolders,
  onSelect, onPlayPath, onRemove, onClear,
  onAddFolder, onRemoveFolder, onToggleFolder, onOpenFile,
}: Props) {
  const [ctxMenu, setCtxMenu] = useState<{ x: number; y: number } | null>(null)
  const menuRef = useRef<HTMLDivElement>(null)

  // 点击菜单外或右键别处关闭
  useEffect(() => {
    if (!ctxMenu) return
    const onDoc = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) setCtxMenu(null)
    }
    document.addEventListener("mousedown", onDoc)
    return () => document.removeEventListener("mousedown", onDoc)
  }, [ctxMenu])

  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault()
    setCtxMenu({ x: e.clientX, y: e.clientY })
  }

  return (
    <aside className="playlist pixel-panel" onContextMenu={handleContextMenu}>
      {ctxMenu && (
        <div
          className="ctx-menu"
          ref={menuRef}
          style={{ left: ctxMenu.x, top: ctxMenu.y }}
        >
          <button className="ctx-item px-font" onClick={() => { setCtxMenu(null); onOpenFile() }}>
            打开文件
          </button>
        </div>
      )}
      <div className="playlist-head">
        <span className="px-font">PLAYLIST</span>
        <div className="playlist-head-actions">
          <button className="px-btn px-mini" title="添加置顶文件夹" onClick={onAddFolder}>
            ＋
          </button>
          <button className="px-btn px-mini" title="清空最近访问" onClick={onClear} disabled={items.length === 0}>
            🗑
          </button>
          <span className="count px-font">{items.length}</span>
        </div>
      </div>

      <div className="playlist-body">
        {/* 置顶文件夹分区 */}
        <div className="pl-section-label px-font">置顶文件夹</div>
        {folders.length === 0 && (
          <p className="pl-section-empty">点击 ＋ 添加文件夹</p>
        )}
        {folders.map((folder) => {
          const vids = folderVideos[folder.id] ?? []
          const expanded = expandedFolders.has(folder.id)
          return (
            <div key={folder.id} className="folder-group">
              <div className="folder-row" onClick={() => onToggleFolder(folder.id)}>
                <span className="folder-caret">{expanded ? "▾" : "▸"}</span>
                <span className="folder-name px-font">{folder.name}</span>
                <span className="folder-count px-font">{vids.length}</span>
                <button
                  className="px-btn item-remove folder-remove"
                  title="移除置顶"
                  onClick={(e) => { e.stopPropagation(); onRemoveFolder(folder.id) }}
                >
                  <CloseIcon size={10} className="px-icon" />
                </button>
              </div>
              {expanded && (
                <div className="folder-videos">
                  {vids.length === 0 && <p className="pl-section-empty">无视频文件</p>}
                  {vids.map((v) => (
                    <button
                      key={v.path}
                      className={`folder-video ${v.path === activeId ? "active" : ""}`}
                      onClick={() => onPlayPath(v.path)}
                    >
                      <PlayIcon size={10} className="px-icon" />
                      <span className="px-font">{v.title}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )
        })}

        {/* 最近访问分区 */}
        <div className="pl-section-label px-font">最近访问</div>
        {items.length === 0 && (
          <div className="empty px-field">
            <div className="px-doll" aria-hidden>
              <span className="doll-head" />
              <span className="doll-body" />
            </div>
            <p className="px-font">暂无最近访问</p>
            <small>打开文件后自动加入</small>
          </div>
        )}
        {items.map((item, i) => (
          <div
            key={item.id}
            className={`playlist-item ${item.path === activeId ? "active" : ""}`}
            onClick={() => onSelect(item)}
          >
            <span className={`play-flag${item.path === activeId ? " on" : ""}`} aria-hidden>▶</span>
            <span className="thumb pixel-panel" />
            <span className="meta">
              <b className="px-font">{item.title}</b>
              <small className="px-font">#{String(i + 1).padStart(2, "0")} · {formatTime(item.duration)}</small>
            </span>
            <button
              className="px-btn item-remove"
              title="从列表移除"
              onClick={(e) => { e.stopPropagation(); onRemove(item.id) }}
            >
              <CloseIcon size={10} className="px-icon" />
            </button>
          </div>
        ))}
      </div>
    </aside>
  )
}
