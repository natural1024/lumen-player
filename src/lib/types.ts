export type PlaybackStatus = "idle" | "playing" | "paused" | "stopped"

export interface MediaInfo {
  path: string
  title: string
  duration: number
  width: number
  height: number
  codec: string
}

export interface PlaybackState {
  status: PlaybackStatus
  position: number
  duration: number
  volume: number
  muted: boolean
  speed: number
  fullscreen: boolean
  hwdec: string
  vo: string
  eof_reached: boolean
}

export interface PlaylistItem {
  id: string
  path: string
  title: string
  duration: number
  progress: number
}

export interface FolderItem {
  id: string
  path: string
  name: string
}

export interface FolderVideo {
  path: string
  title: string
}

export interface SubtitleTrack {
  id: number
  label: string
  language: string
  selected: boolean
}

export const defaultPlaybackState: PlaybackState = {
  status: "idle",
  position: 0,
  duration: 0,
  volume: 80,
  muted: false,
  speed: 1,
  fullscreen: false,
  hwdec: "auto-safe",
  vo: "gpu-next",
  eof_reached: false,
}
