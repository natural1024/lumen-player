interface Props {
  onClose: () => void
}

const KEYS: Array<{ key: string; desc: string }> = [
  { key: "SPACE", desc: "播放 / 暂停" },
  { key: "← →", desc: "快退 / 快进 5 秒" },
  { key: "↑ ↓", desc: "音量 + / -" },
  { key: "F", desc: "全屏" },
  { key: "ESC", desc: "退出全屏" },
  { key: "滚轮", desc: "画面区调音量" },
  { key: "双击", desc: "画面区全屏" },
  { key: "?", desc: "开关本面板" },
]

/**
 * 快捷键面板：像素风弹层，`?` 呼出，ESC 或再按 `?` 关闭。
 */
export function ShortcutPanel({ onClose }: Props) {
  return (
    <div className="shortcut-overlay" onClick={onClose}>
      <div className="shortcut-panel pixel-panel" onClick={(e) => e.stopPropagation()}>
        <div className="shortcut-head">
          <span className="px-font">快捷键</span>
          <button className="px-btn shortcut-close" onClick={onClose} aria-label="关闭">✕</button>
        </div>
        <div className="shortcut-list">
          {KEYS.map((k) => (
            <div key={k.key} className="shortcut-row">
              <span className="shortcut-key px-font">{k.key}</span>
              <span className="px-font">{k.desc}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  )
}
