/**
 * 像素加载态动画：像素块流水（缓冲指示），零位图，纯 CSS。
 * 在「打开文件后到进入播放」的空档显示。
 */
export function LoadingPixel() {
  return (
    <div className="loading-pixel" aria-label="加载中">
      {Array.from({ length: 8 }).map((_, i) => (
        <span key={i} className="lp-dot" style={{ animationDelay: `${i * 0.1}s` }} />
      ))}
    </div>
  )
}
