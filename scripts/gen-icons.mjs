import sharp from "sharp"
import pngToIco from "png-to-ico"
import { readFileSync, writeFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { dirname, resolve } from "node:path"

const __dirname = dirname(fileURLToPath(import.meta.url))
const iconsDir = resolve(__dirname, "../src-tauri/icons")

const svg = readFileSync(resolve(iconsDir, "icon.svg"))
const png = await sharp(svg).resize(1024, 1024).png().toBuffer()
writeFileSync(resolve(iconsDir, "icon.png"), png)
writeFileSync(resolve(iconsDir, "icon.ico"), await pngToIco(png))
console.log("icons generated")
