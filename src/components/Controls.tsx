import { formatTime } from "../lib/format"
import type { PlaybackState } from "../lib/types"
import {
  PlayIcon, PauseIcon, PrevIcon, NextIcon,
  VolumeIcon, FullscreenIcon, PipIcon, StopIcon,
} from "../lib/pixel-icons"

interface Props {
  state: PlaybackState
  onToggle: () => void
  onSeek: (seconds: number) => void
  onVolume: (volume: number) => void
  onStop?: () => void
  onToggleFullscreen?: () => void
  onTogglePip?: () => void
  onSpeed?: (speed: number) => void
}

// 市面播放器通用倍速档位，循环切换
const SPEED_STEPS = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0]

// 倍速显示：去掉多余的尾随零（1.50× → 1.5×，1.00× → 1.0×），避免文字过长溢出
function formatSpeed(s: number): string {
  return `${parseFloat(s.toFixed(2))}×`
}

export function Controls({ state, onToggle, onSeek, onVolume, onStop, onToggleFullscreen, onTogglePip, onSpeed }: Props) {
  const pct = state.duration > 0 ? (state.position / state.duration) * 100 : 0
  const playing = state.status === "playing"

  // 点击倍速：循环到下一档
  const cycleSpeed = () => {
    if (!onSpeed) return
    const cur = state.speed
    const idx = SPEED_STEPS.findIndex((s) => Math.abs(s - cur) < 0.01)
    const next = idx >= 0 ? SPEED_STEPS[(idx + 1) % SPEED_STEPS.length] : 1.0
    onSpeed(next)
  }

  return (
    <div className="controls pixel-panel">
      <input
        className="timeline"
        type="range"
        min={0}
        max={Math.max(state.duration, 1)}
        step={0.1}
        value={state.position}
        onChange={(e) => onSeek(Number(e.target.value))}
        style={{ "--progress": `${pct}%` } as React.CSSProperties}
        aria-label="播放进度"
      />
      <div className="control-row">
        <button className="px-btn" onClick={onToggle} aria-label={playing ? "暂停" : "播放"}>
          {playing ? <PauseIcon size={16} className="px-icon" /> : <PlayIcon size={16} className="px-icon" />}
        </button>
        <button className="px-btn" onClick={onStop} aria-label="停止" title="中断播放">
          <StopIcon size={14} className="px-icon" />
        </button>
        <button className="px-btn" onClick={() => onSeek(state.position - 10)} aria-label="后退 10 秒">
          <PrevIcon size={16} className="px-icon" />
        </button>
        <button className="px-btn" onClick={() => onSeek(state.position + 10)} aria-label="前进 10 秒">
          <NextIcon size={16} className="px-icon" />
        </button>
        <span className="time px-font">{formatTime(state.position)} / {formatTime(state.duration)}</span>
        <span className="spacer" />
        <span className="cc px-font" title="字幕">CC</span>
        <button className="px-btn speed px-font" title="倍速" onClick={cycleSpeed} aria-label="倍速">
          {formatSpeed(state.speed)}
        </button>
        <VolumeIcon size={14} className="px-icon volume-glyph" />
        <input
          className="volume"
          type="range"
          min={0}
          max={100}
          value={state.volume}
          onChange={(e) => onVolume(Number(e.target.value))}
          aria-label="音量"
        />
        <button className="px-btn" aria-label="画中画" title="画中画" onClick={onTogglePip}>
          <PipIcon size={16} className="px-icon" />
        </button>
        <button className="px-btn" aria-label="全屏" title="全屏" onClick={onToggleFullscreen}>
          <FullscreenIcon size={16} className="px-icon" />
        </button>
      </div>
    </div>
  )
}
