import { useRef } from "react"
import { useBackground } from "../lib/background"
import { fileToBackgroundDataUrl } from "../lib/image"

interface Props {
  onClose: () => void
}

const IMAGE_FILTER = {
  name: "图片文件",
  extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif"],
}

export function BackgroundPanel({ onClose }: Props) {
  const { custom, setCustom } = useBackground()
  const inputRef = useRef<HTMLInputElement>(null)

  const handlePick = () => {
    inputRef.current?.click()
  }

  const handleFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0]
    e.target.value = "" // 允许重复选择同一文件
    if (!file) return
    try {
      const dataUrl = await fileToBackgroundDataUrl(file)
      setCustom(dataUrl)
    } catch (err) {
      console.error("set background failed:", err)
    }
  }

  return (
    <div className="theme-overlay" onClick={onClose}>
      <div className="theme-panel pixel-panel" onClick={(e) => e.stopPropagation()}>
        <div className="theme-head">
          <span className="px-font">背景图</span>
          <button className="px-btn theme-close" onClick={onClose} aria-label="关闭">✕</button>
        </div>

        <div className="bg-preview">
          {custom ? (
            <img src={custom} alt="自定义背景" />
          ) : (
            <span className="bg-preview-default px-font">默认蕾姆背景</span>
          )}
        </div>

        <div className="bg-actions">
          <button className="px-btn bg-btn" onClick={handlePick}>选择图片</button>
          <button
            className="px-btn bg-btn"
            onClick={() => setCustom(null)}
            disabled={!custom}
          >
            恢复默认
          </button>
        </div>

        <input
          ref={inputRef}
          type="file"
          accept={IMAGE_FILTER.extensions.map((x) => `.${x}`).join(",")}
          style={{ display: "none" }}
          onChange={handleFile}
        />
      </div>
    </div>
  )
}
