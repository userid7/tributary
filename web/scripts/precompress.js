// Writes a .gz next to every built .js/.css/.svg/.html over 1 KB, so the Rust server (src/assets.rs)
// can send the compressed bytes without compressing on each request. node:zlib only, no new package.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'

const WORTH_IT = /\.(js|css|svg|html)$/
const MIN_BYTES = 1024

export function precompressDir(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true, recursive: true })) {
    if (!entry.isFile() || !WORTH_IT.test(entry.name)) continue
    const file = join(entry.parentPath, entry.name)
    const bytes = readFileSync(file)
    if (bytes.length > MIN_BYTES) writeFileSync(`${file}.gz`, gzipSync(bytes, { level: 9 }))
  }
}

export function precompress() {
  return {
    name: 'tributary-precompress',
    apply: 'build',
    writeBundle: (options) => precompressDir(options.dir),
  }
}
