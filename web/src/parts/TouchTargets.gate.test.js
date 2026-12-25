import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import path from 'node:path'

// happy-dom does no layout, so these pin the coarse-pointer rules themselves (F10, F34).
const src = (file) => readFileSync(path.resolve('src', file), 'utf8').replace(/\r\n/g, '\n')

describe('44 px tap areas on touch', () => {
  it.each([
    ['screens/AdminUsers.svelte', /@media \(pointer: coarse\) \{[\s\S]*?\.user-link::after \{[^}]*height: var\(--touch-target\)/],
    ['screens/Profile.svelte', /@media \(pointer: coarse\) \{\s*\.nav-link::after \{[^}]*height: var\(--touch-target\)/],
    ['parts/StatusManager.svelte', /@media \(pointer: coarse\) \{\s*\.actions :global\(\.btn\) \{\s*min-width: var\(--touch-target\)/],
    ['parts/CustomFieldsManager.svelte', /@media \(pointer: coarse\) \{\s*\.actions :global\(\.btn\) \{\s*min-width: var\(--touch-target\)/],
  ])('%s', (file, rule) => {
    expect(src(file)).toMatch(rule)
  })
})
