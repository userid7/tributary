import { describe, it, expect } from 'vitest'
import { checkNewPassword } from './password.js'

describe('checkNewPassword', () => {
  it('flags a short password and a mismatch separately', () => {
    expect(checkNewPassword('short', 'short')).toMatchObject({ password: expect.any(String), confirm: undefined })
    expect(checkNewPassword('long enough pw!', 'other')).toMatchObject({ password: undefined, confirm: expect.any(String) })
  })

  it('accepts twelve characters that match, counting by character not byte', () => {
    expect(checkNewPassword('abcdefghijkl', 'abcdefghijkl')).toEqual({ password: undefined, confirm: undefined })
    expect(checkNewPassword('ééééééééééé', 'ééééééééééé').password).toBeDefined()
  })
})
