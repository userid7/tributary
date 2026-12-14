import { fields as t } from './strings/account.js'

export const MIN_PASSWORD_CHARS = 12

// Field errors for the new-password pair. Same rule as the server (SPEC section 13).
export function checkNewPassword(password, confirm) {
  return {
    password: [...password].length < MIN_PASSWORD_CHARS ? t.tooShort : undefined,
    confirm: password !== confirm ? t.mismatch : undefined,
  }
}
