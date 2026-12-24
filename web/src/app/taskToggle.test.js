import { describe, it, expect } from 'vitest'
import { tickLine } from './taskToggle.js'

describe('tickLine', () => {
  const md = '- [ ] one\n  - [x] nested\n1. [ ] numbered\n> - [ ] quoted\n```\n- [ ] in code\n```\n* [X] star\n'

  it('changes exactly the one character of the named line', () => {
    expect(tickLine(md, 1, true)).toBe(md.replace('- [ ] one', '- [x] one'))
    expect(tickLine(md, 2, false)).toBe(md.replace('- [x] nested', '- [ ] nested'))
    expect(tickLine(md, 3, true)).toBe(md.replace('1. [ ] numbered', '1. [x] numbered'))
    expect(tickLine(md, 4, true)).toBe(md.replace('> - [ ] quoted', '> - [x] quoted'))
    expect(tickLine(md, 8, false)).toBe(md.replace('* [X] star', '* [ ] star'))
  })

  it('leaves a line that is not a task box alone and says so', () => {
    expect(tickLine(md, 5, true)).toBeNull() // a fence
    expect(tickLine('plain [ ] text\n', 1, true)).toBeNull()
    expect(tickLine(md, 99, true)).toBeNull()
  })
})
