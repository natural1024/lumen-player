import { create } from "zustand"
import { persist } from "zustand/middleware"

interface BackgroundState {
  /** 自定义背景图（dataURL），null 表示使用内置默认蕾姆图 */
  custom: string | null
  setCustom: (dataUrl: string | null) => void
}

/**
 * 自定义背景图存储。图片经前端压缩后以 dataURL 形式持久化到 localStorage，
 * 避免引入 Tauri asset 协议配置，也规避原始大图撑爆存储空间。
 */
export const useBackground = create<BackgroundState>()(
  persist(
    (set) => ({
      custom: null,
      setCustom: (dataUrl) => set({ custom: dataUrl }),
    }),
    { name: "lumen-background" },
  ),
)
