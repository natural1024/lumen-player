import { invoke } from "@tauri-apps/api/core"
import type { MediaInfo, PlaybackState, PlaylistItem, SubtitleTrack, FolderItem, FolderVideo } from "./types"

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args)
}

export const api = {

  openFile: (path: string) => call<MediaInfo>("open_file", { path }),
  play: () => call<void>("play"),
  pause: () => call<void>("pause"),
  togglePlay: () => call<void>("toggle_play"),
  stop: () => call<void>("stop"),
  seek: (seconds: number) => call<void>("seek", { seconds }),
  seekBy: (delta: number) => call<void>("seek_by", { delta }),
  setVolume: (volume: number) => call<void>("set_volume", { volume }),
  setSpeed: (speed: number) => call<void>("set_speed", { speed }),
  setHwdec: (mode: string) => call<void>("set_hwdec", { mode }),
  getState: () => call<PlaybackState>("get_state"),

  listPlaylist: () => call<PlaylistItem[]>("list_playlist"),
  addToPlaylist: (path: string) => call<PlaylistItem>("add_to_playlist", { path }),
  removeFromPlaylist: (id: string) => call<void>("remove_from_playlist", { id }),
  clearPlaylist: () => call<void>("clear_playlist"),
  playPlaylistItem: (id: string) => call<MediaInfo>("play_playlist_item", { id }),

  addFolder: (path: string) => call<FolderItem>("add_folder", { path }),
  listFolders: () => call<FolderItem[]>("list_folders"),
  removeFolder: (id: string) => call<void>("remove_folder", { id }),
  listFolderVideos: (folderId: string) => call<FolderVideo[]>("list_folder_videos", { folderId }),

  listSubtitles: () => call<SubtitleTrack[]>("list_subtitles"),
  selectSubtitle: (id: number) => call<void>("select_subtitle", { id }),
  findLocalSubtitles: (videoPath: string) => call<SubtitleTrack[]>("find_local_subtitles", { videoPath }),

  getWatchProgress: (path: string) => call<number>("get_watch_progress", { path }),
  saveWatchProgress: (path: string, seconds: number) =>
    call<void>("save_watch_progress", { path, seconds }),

  startSynthesis: () => call<number>("start_synthesis"),
  attachVideo: (hwnd: string) => call<number>("attach_video", { hwnd }),
  syncVideoSize: () => call<void>("sync_video_size"),
  setVideoRect: (x: number, y: number, w: number, h: number) =>
    call<void>("set_video_rect", { x, y, w, h }),
  setPip: (enabled: boolean) => call<void>("set_pip", { enabled }),
  appReady: () => call<void>("app_ready"),
  takeOpenPath: () => call<string | null>("take_open_path"),
}
