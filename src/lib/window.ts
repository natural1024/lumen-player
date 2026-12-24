import { getCurrentWindow } from "@tauri-apps/api/window"

let current = null as ReturnType<typeof getCurrentWindow> | null

function win() {
  if (typeof window === "undefined") return null
  if (!("__TAURI_INTERNALS__" in window)) return null
  if (!current) current = getCurrentWindow()
  return current
}

export async function toggleFullscreen(): Promise<boolean> {
  const w = win()
  if (!w) return false
  const isFullscreen = await w.isFullscreen()
  await w.setFullscreen(!isFullscreen)
  return !isFullscreen
}

export async function isFullscreen(): Promise<boolean> {
  const w = win()
  if (!w) return false
  return w.isFullscreen()
}

export async function minimize(): Promise<boolean> {
  const w = win()
  if (!w) return false
  await w.minimize()
  return true
}
