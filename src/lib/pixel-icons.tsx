/**
 * 二期像素图标库 —— 全部 SVG 手绘 16×16 网格像素风，零位图资源。
 * fill 统一用 currentColor，随组件 color / accent 变量换色。
 * 每个图标由 shape-rendering="crispEdges" 保证像素锐利不发虚。
 */

type IconProps = { size?: number; className?: string }

const base = (size: number) => ({
  width: size,
  height: size,
  viewBox: "0 0 16 16",
  shapeRendering: "crispEdges" as const,
  fill: "currentColor",
  xmlns: "http://www.w3.org/2000/svg",
})

/** 播放 ▶（像素三角） */
export function PlayIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M4 2h2v2h2v2h2v2h2v2h-2v2h-2v2h-2v-2h-2v-2H4V8h2V6h2V4h-2V2z" />
    </svg>
  )
}

/** 暂停 ❚❚（像素双竖条） */
export function PauseIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M4 2h3v12H4zM9 2h3v12H9z" />
    </svg>
  )
}

/** 后退 «（像素双三角向左） */
export function PrevIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M8 3L3 8l5 5V3zM14 3L9 8l5 5V3z" />
    </svg>
  )
}

/** 前进 »（像素双三角向右） */
export function NextIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M8 3l5 5-5 5V3zM2 3l5 5-5 5V3z" />
    </svg>
  )
}

/** 音量（像素喇叭 + 声波） */
export function VolumeIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M3 6h2l3-3v10l-3-3H3V6zM11 5h1v6h-1zM13 3h1v10h-1z" />
    </svg>
  )
}

/** 全屏 ⛶（像素四角括号） */
export function FullscreenIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M2 2h4v2H4v2H2V2zM10 2h4v4h-2V4h-2V2zM2 10h2v2h2v2H2v-4zM10 10h4v4h-4v-2h2v-2h-2v-2z" />
    </svg>
  )
}

/** 画中画 ▣（像素套框） */
export function PipIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M2 2h12v12H2V2zm2 2v8h8V4H4zm4 1h3v2H8V5z" />
    </svg>
  )
}

/** 主题（像素调色板 / 菱形） */
export function PaletteIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M8 1l7 7-7 7-7-7 7-7zM8 4L4 8l4 4 4-4-4-4z" />
    </svg>
  )
}

/** 关闭 ✕（像素叉） */
export function CloseIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M3 3h2v2h2V3h2v2h2v2h-2v2h2v2h-2v2H7v-2H5v2H3v-2h2V7H3V5h2V3z" />
    </svg>
  )
}

/** 停止 ■（像素方块，中断播放） */
export function StopIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <rect x="3" y="3" width="10" height="10" />
    </svg>
  )
}

/** 齿轮 ⚙（像素设置） */
export function GearIcon({ size = 16, className }: IconProps) {
  return (
    <svg {...base(size)} className={className} aria-hidden>
      <path d="M7 1h2v2h2v2h2v2h-1v2h1v2h-2v2h-2v2H7v-2H5v-2H3v-2h1V7H3V5h2V3h2V1zm1 4v1h1v1h1v2h-1v1h-1v1H7v-1H6v-1H5V7h1V6h1V5h1z" />
    </svg>
  )
}
