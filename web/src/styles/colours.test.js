import { describe, it, expect } from 'vitest'
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'

const SRC_DIR = resolve(import.meta.dirname, '..')
const TOKENS_FILE = resolve(SRC_DIR, 'styles', 'tokens.css')
const COLOUR_PATTERN = new RegExp('#[0-9a-fA-F]{3,8}\\b|rgb' + '\\(', 'g')

function collectFiles(dir) {
  const results = []
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry)
    if (statSync(full).isDirectory()) {
      results.push(...collectFiles(full))
    } else if (
      (full.endsWith('.svelte') || full.endsWith('.js') || full.endsWith('.css')) &&
      !full.endsWith('.test.js') &&
      full !== TOKENS_FILE
    ) {
      results.push(full)
    }
  }
  return results
}

describe('design token colour rule', () => {
  it('tokens.css exists and defines light and dark themes', () => {
    const tokens = readFileSync(TOKENS_FILE, 'utf8')
    expect(tokens).toContain('[data-theme="light"]')
    expect(tokens).toContain('[data-theme="dark"]')
  })

  it('no .svelte, .js, or other .css file under src/ contains a hex colour or rgb(', () => {
    const violations = []
    for (const file of collectFiles(SRC_DIR)) {
      const content = readFileSync(file, 'utf8')
      const matches = content.match(COLOUR_PATTERN)
      if (matches) {
        violations.push(`${relative(SRC_DIR, file)}: ${matches.join(', ')}`)
      }
    }
    expect(violations).toEqual([])
  })
})
