import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import FormAlert from './FormAlert.svelte'

describe('FormAlert', () => {
  it('is an alert with a title word and one sentence', () => {
    render(FormAlert, { title: 'Account locked.', message: 'Try again at 14:32.' })
    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain('Account locked.')
    expect(alert.textContent).toContain('Try again at 14:32.')
  })
})
