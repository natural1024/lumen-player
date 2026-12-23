import ReactDOM from "react-dom/client"
import App from "./App"
import "./styles.css"

// NOTE: StrictMode is intentionally NOT used. Its dev-only double-mount
// (mount -> unmount -> mount) interacts badly with the one-shot
// `startSynthesis()` effect: the first mount's async result is discarded
// (disposed), and the second mount's module-level guard returns early, leaving
// `synthesized` permanently false — the video never embeds. The backend's
// `synth_init` mutex already makes duplicate synthesis calls idempotent, so
// the double-mount safety net is unnecessary here.
ReactDOM.createRoot(document.getElementById("root")!).render(<App />)

