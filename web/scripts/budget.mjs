// First-load JS budget (FRONTEND.md rule 11): for each screen, the entry chunk plus every chunk
// the screen imports, gzipped. Run with `npm run budget`; exits 1 if a screen is over.
import { readFileSync } from 'node:fs'
import { gzipSync } from 'node:zlib'

const dist = new URL('../node_modules/.budget/', import.meta.url) // a separate build, so web/dist never gets a manifest
const manifest = JSON.parse(readFileSync(new URL('.vite/manifest.json', dist)))
const KB = 1024
const limit = (screen) => (/\/(Admin|SpaceSettings)/.test(screen) ? 40 : 35) * KB

function walk(key, seen) {
  if (!manifest[key] || seen.has(key)) return seen
  seen.add(key)
  for (const i of manifest[key].imports ?? []) walk(i, seen)
  return seen
}

const entry = walk(Object.keys(manifest).find((k) => manifest[k].isEntry), new Set())
let over = false
for (const key of Object.keys(manifest).filter((k) => k.includes('screens/')).sort()) {
  let bytes = 0
  for (const k of walk(key, new Set(entry))) bytes += gzipSync(readFileSync(new URL(manifest[k].file, dist))).length
  const bad = bytes > limit(key)
  over ||= bad
  console.log(`${bad ? 'OVER' : 'ok  '} ${(bytes / KB).toFixed(1)} KB / ${limit(key) / KB} KB  ${key}`)
}
process.exit(over ? 1 : 0)
