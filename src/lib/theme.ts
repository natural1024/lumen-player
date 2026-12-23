import { create } from "zustand"
import { persist } from "zustand/middleware"

export type ThemeName = "sakura" | "nebula" | "mint" | "custom"

export interface ThemePalette {
  name: ThemeName
  label: string
  /** CSS 变量集合，应用到 document.documentElement */
  vars: Record<string, string>
}

export const THEMES: Record<ThemeName, ThemePalette> = {
  sakura: {
    name: "sakura",
    label: "樱花粉",
    vars: {
      "--pink": "#ff8fb8",
      "--lav": "#a98bff",
      "--cyan": "#7adcf7",
      "--bg": "#0b0917",
      "--panel": "#130f22",
      "--surface": "#1a1530",
      // 二期像素 token（三主题共用结构，色值随主题微调）
      "--px-line": "#2b2348",
      "--px-line-bright": "#5c4f96",
      "--px-grid": "rgba(255, 143, 184, 0.06)",
      "--px-star": "rgba(255, 143, 184, 0.35)",
      "--px-text": "#f6f2fb",
    },
  },
  nebula: {
    name: "nebula",
    label: "星空紫",
    vars: {
      "--pink": "#b07cff",
      "--lav": "#7c5cff",
      "--cyan": "#6ad0ff",
      "--bg": "#070711",
      "--panel": "#121022",
      "--surface": "#1a1832",
      "--px-line": "#2a2448",
      "--px-line-bright": "#6a5aa8",
      "--px-grid": "rgba(176, 124, 255, 0.06)",
      "--px-star": "rgba(176, 124, 255, 0.35)",
      "--px-text": "#f4f0ff",
    },
  },
  mint: {
    name: "mint",
    label: "薄荷蓝",
    vars: {
      "--pink": "#5eead4",
      "--lav": "#7dd3fc",
      "--cyan": "#a5f3fc",
      "--bg": "#071012",
      "--panel": "#0f1b1e",
      "--surface": "#152528",
      "--px-line": "#173b40",
      "--px-line-bright": "#2f7a80",
      "--px-grid": "rgba(94, 234, 212, 0.06)",
      "--px-star": "rgba(94, 234, 212, 0.35)",
      "--px-text": "#eafdfa",
    },
  },
  custom: {
    name: "custom",
    label: "自定义",
    vars: {
      // 占位：实际色值由用户调色板写入（见 applyVars 的 custom 分支）
      "--pink": "#ff8fb8",
      "--lav": "#a98bff",
      "--cyan": "#7adcf7",
      "--bg": "#0b0917",
      "--panel": "#130f22",
      "--surface": "#1a1530",
      "--px-line": "#2b2348",
      "--px-line-bright": "#5c4f96",
      "--px-grid": "rgba(255, 143, 184, 0.06)",
      "--px-star": "rgba(255, 143, 184, 0.35)",
      "--px-text": "#f6f2fb",
    },
  },
}

/**
 * 二期像素设计系统 —— 字号 token（8px 整数倍，杜绝半像素发虚）。
 * 像素风正文字号严格锁定在 8 的整数倍：8 / 12 / 16 / 24。
 * 12 例外为 UI 小字（非像素绘制场景），像素字形仅在 8/16/24 上呈现。
 */
export const PX_FONT = {
  xs: "8px",
  sm: "12px",
  md: "16px",
  lg: "24px",
} as const

interface ThemeState {
  theme: ThemeName
  accent: string | null
  /** 自定义调色板三色（仅 theme === "custom" 时生效） */
  custom: { pink: string; lav: string; cyan: string }
  setTheme: (t: ThemeName) => void
  setAccent: (color: string | null) => void
  setCustom: (patch: Partial<{ pink: string; lav: string; cyan: string }>) => void
}

function applyVars(theme: ThemeName, accent: string | null, custom: ThemeState["custom"]) {
  const root = document.documentElement
  let palette = THEMES[theme]
  // 自定义主题：三色取调色板，其余 token 沿用 sakura 深色基底
  if (theme === "custom") {
    const base = THEMES.sakura.vars
    palette = { ...THEMES.sakura, vars: { ...base } }
    palette.vars["--pink"] = custom.pink
    palette.vars["--lav"] = custom.lav
    palette.vars["--cyan"] = custom.cyan
  }
  for (const [k, v] of Object.entries(palette.vars)) {
    root.style.setProperty(k, v)
  }
  // 自定义强调色覆盖 --pink（accent 为主强调色）。
  // custom 主题下主色由调色板独立控制，accent 不再覆盖，避免二者争抢同一变量。
  if (accent && theme !== "custom") {
    root.style.setProperty("--pink", accent)
  }
}

export const useTheme = create<ThemeState>()(
  persist(
    (set, get) => ({
      theme: "sakura",
      accent: null,
      custom: { pink: "#ff8fb8", lav: "#a98bff", cyan: "#7adcf7" },
      setTheme: (t) => {
        set({ theme: t })
        applyVars(t, get().accent, get().custom)
      },
      setAccent: (color) => {
        set({ accent: color })
        applyVars(get().theme, color, get().custom)
      },
      setCustom: (patch) => {
        const custom = { ...get().custom, ...patch }
        set({ custom })
        if (get().theme === "custom") applyVars("custom", get().accent, custom)
      },
    }),
    {
      name: "lumen-theme",
      onRehydrateStorage: () => (state) => {
        if (state) applyVars(state.theme, state.accent, state.custom ?? { pink: "#ff8fb8", lav: "#a98bff", cyan: "#7adcf7" })
      },
    },
  ),
)

/** 在应用启动时调用一次，确保持久化的主题立即生效。 */
export function initTheme() {
  const { theme, accent, custom } = useTheme.getState()
  applyVars(theme, accent, custom)
}
