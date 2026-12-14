import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import Tag from './Tag.svelte'

describe('Tag', () => {
  it('renders text with sans styling by default', () => {
    render(Tag, { text: 'draft' })
    const el = screen.getByText('draft')
    expect(el.hasAttribute('data-mono')).toBe(false)
  })

  it('marks data-mono when mono is true', () => {
    render(Tag, { text: 'via Claude Code', mono: true })
    const el = screen.getByText('via Claude Code')
    expect(el.getAttribute('data-mono')).toBe('true')
  })
})
