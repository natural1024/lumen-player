import { THEMES, useTheme } from "../lib/theme"

interface Props {
  onClose: () => void
}

export function ThemePanel({ onClose }: Props) {
  const { theme, accent, custom, setTheme, setAccent, setCustom } = useTheme()

  return (
    <div className="theme-overlay" onClick={onClose}>
      <div className="theme-panel pixel-panel" onClick={(e) => e.stopPropagation()}>
        <div className="theme-head">
          <span className="px-font">主题</span>
          <button className="px-btn theme-close" onClick={onClose} aria-label="关闭">✕</button>
        </div>
        <div className="theme-row">
          {Object.values(THEMES).map((t) => (
            <button
              key={t.name}
              className={`theme-chip ${theme === t.name ? "active" : ""}`}
              onClick={() => setTheme(t.name)}
            >
              <span
                className="theme-swatch"
                style={{ background: `linear-gradient(120deg, ${t.vars["--pink"]}, ${t.vars["--lav"]})` }}
              />
              {t.label}
            </button>
          ))}
        </div>
        <label className="accent-row">
          <span>强调色</span>
          <input
            type="color"
            value={accent ?? THEMES[theme].vars["--pink"]}
            onChange={(e) => setAccent(e.target.value)}
          />
          <button className="accent-reset" onClick={() => setAccent(null)} title="恢复预设强调色">
            ↺
          </button>
        </label>
        {theme === "custom" && (
          <div className="palette-row">
            <span className="palette-title">自定义调色板</span>
            <label className="palette-item">
              <span>主色</span>
              <input type="color" value={custom.pink} onChange={(e) => setCustom({ pink: e.target.value })} />
            </label>
            <label className="palette-item">
              <span>次色</span>
              <input type="color" value={custom.lav} onChange={(e) => setCustom({ lav: e.target.value })} />
            </label>
            <label className="palette-item">
              <span>青色</span>
              <input type="color" value={custom.cyan} onChange={(e) => setCustom({ cyan: e.target.value })} />
            </label>
          </div>
        )}
      </div>
    </div>
  )
}
