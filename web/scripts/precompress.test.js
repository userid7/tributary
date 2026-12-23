import { mkdtempSync, mkdirSync, writeFileSync, existsSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { gunzipSync } from 'node:zlib'
import { expect, test } from 'vitest'
import { precompressDir } from './precompress.js'

test('writes a .gz only for compressible files over 1 KB, nested ones included', () => {
  const dir = mkdtempSync(join(tmpdir(), 'trib-gz-'))
  try {
    mkdirSync(join(dir, 'assets'))
    const big = 'a'.repeat(5000)
    writeFileSync(join(dir, 'assets', 'app-abc.js'), big)
    writeFileSync(join(dir, 'assets', 'small.css'), 'a{}')
    writeFileSync(join(dir, 'assets', 'font.woff2'), big)
    precompressDir(dir)
    expect(gunzipSync(readFileSync(join(dir, 'assets', 'app-abc.js.gz'))).toString()).toBe(big)
    expect(existsSync(join(dir, 'assets', 'small.css.gz'))).toBe(false)
    expect(existsSync(join(dir, 'assets', 'font.woff2.gz'))).toBe(false)
  } finally {
    rmSync(dir, { recursive: true })
  }
})
