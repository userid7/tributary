// First-load JS budget (FRONTEND.md rule 11): for each screen, the entry chunk plus every chunk
// the screen imports, gzipped. Run with `npm run budget`; exits 1 if a screen is over.
import { readFileSync } from 'node:fs'
import { gzipSync } from 'node:zlib'

const dist = new URL('../node_modules/.budget/', import.meta.url) // a separate build, so web/dist never gets a manifest
const manifest = JSON.parse(readFileSync(new URL('.vite/manifest.json', dist)))
const KB = 1024
// Page screens (view, new, edit, history, diff) and Search carry the tree, breadcrumbs, actor line and page actions; admin,
// settings and Connect an agent (the client text, tabs and status box) are opened rarely. Both get 40 KB. Entry screens (Login, Home, Space, Profile) keep 35.
const limit = (screen) => (/\/(Admin|ConnectAgent|SpaceSettings|Search|History|Diff|Inbox|NotificationSettings|Ticket|MyTickets|Board|Backlog|SprintReport|\w*Page\.svelte)/.test(screen) ? 40 : 35) * KB

function walk(key, seen) {
  if (!manifest[key] || seen.has(key)) return seen
  seen.add(key)
  for (const i of manifest[key].imports ?? []) walk(i, seen)
  return seen
}

const entry = walk(Object.keys(manifest).find((k) => manifest[k].isEntry), new Set())
let over = false
// The editor (Tiptap) is its own chunk, reached only by import(): no screen may pull it in statically.
const editorKey = Object.keys(manifest).find((k) => k.endsWith('editor/Editor.svelte'))
const editorChunks = walk(editorKey, new Set())
for (const k of entry) editorChunks.delete(k)
const editorBytes = [...editorChunks].reduce((n, k) => n + gzipSync(readFileSync(new URL(manifest[k].file, dist))).length, 0)
console.log(`editor chunk (loaded on demand, not in any first load): ${(editorBytes / KB).toFixed(1)} KB gzipped`)
for (const key of Object.keys(manifest).filter((k) => k.includes('screens/')).sort()) {
  let bytes = 0
  const keys = walk(key, new Set(entry))
  if (key !== editorKey && keys.has(editorKey)) {
    console.log(`OVER ${key} imports the editor statically`)
    over = true
  }
  for (const k of keys) bytes += gzipSync(readFileSync(new URL(manifest[k].file, dist))).length
  const bad = bytes > limit(key)
  over ||= bad
  console.log(`${bad ? 'OVER' : 'ok  '} ${(bytes / KB).toFixed(1)} KB / ${limit(key) / KB} KB  ${key}`)
}
process.exit(over ? 1 : 0)
