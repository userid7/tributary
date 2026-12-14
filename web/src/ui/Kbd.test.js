import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import { createRawSnippet } from 'svelte'
import Kbd from './Kbd.svelte'

describe('Kbd', () => {
  it('renders key text inside a <kbd> element', () => {
    render(Kbd, { text: '/' })
    const el = screen.getByText('/')
    expect(el.tagName).toBe('KBD')
  })

  it('supports children snippet as fallback', () => {
    const children = createRawSnippet(() => ({
      render: () => '<span>Ctrl+K</span>',
    }))
    render(Kbd, { children })
    const el = screen.getByText('Ctrl+K').closest('kbd')
    expect(el).toBeTruthy()
  })
})
