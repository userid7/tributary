import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { createRawSnippet } from 'svelte'
import Button from './Button.svelte'

function textSnippet(text) {
  return createRawSnippet(() => ({
    render: () => `<span>${text}</span>`,
  }))
}

describe('Button', () => {
  it('renders a button by default and fires onclick', async () => {
    const onclick = vi.fn()
    render(Button, {
      variant: 'primary',
      onclick,
      children: textSnippet('Save page'),
    })

    const btn = screen.getByRole('button', { name: 'Save page' })
    expect(btn.tagName).toBe('BUTTON')
    expect(btn.dataset.variant).toBe('primary')

    await fireEvent.click(btn)
    expect(onclick).toHaveBeenCalledTimes(1)
  })

  it('renders an <a> when href is provided', () => {
    render(Button, {
      href: '/spaces/eng',
      variant: 'ghost',
      size: 'mini',
      children: textSnippet('Open space'),
    })

    const link = screen.getByRole('link', { name: 'Open space' })
    expect(link.tagName).toBe('A')
    expect(link.getAttribute('href')).toBe('/spaces/eng')
    expect(link.dataset.variant).toBe('ghost')
    expect(link.dataset.size).toBe('mini')
  })

  it('blocks clicks when disabled on button and anchor', async () => {
    const onBtnClick = vi.fn()
    render(Button, {
      disabled: true,
      onclick: onBtnClick,
      children: textSnippet('Disabled button'),
    })
    const btn = screen.getByRole('button', { name: 'Disabled button' })
    expect(btn.disabled).toBe(true)
    await fireEvent.click(btn)
    expect(onBtnClick).not.toHaveBeenCalled()

    const onLinkClick = vi.fn()
    render(Button, {
      href: '/spaces/eng',
      disabled: true,
      onclick: onLinkClick,
      children: textSnippet('Disabled link'),
    })
    const link = screen.getByText('Disabled link').closest('a')
    expect(link.getAttribute('aria-disabled')).toBe('true')
    await fireEvent.click(link)
    expect(onLinkClick).not.toHaveBeenCalled()
  })

  it('blocks clicks and marks aria-busy when loading', async () => {
    const onBtnClick = vi.fn()
    render(Button, {
      loading: true,
      onclick: onBtnClick,
      children: textSnippet('Saving'),
    })
    const btn = screen.getByRole('button', { name: 'Saving' })
    expect(btn.disabled).toBe(true)
    expect(btn.getAttribute('aria-busy')).toBe('true')
    await fireEvent.click(btn)
    expect(onBtnClick).not.toHaveBeenCalled()

    const onLinkClick = vi.fn()
    render(Button, {
      href: '/spaces/eng',
      loading: true,
      onclick: onLinkClick,
      children: textSnippet('Loading link'),
    })
    const link = screen.getByText('Loading link').closest('a')
    expect(link.getAttribute('aria-busy')).toBe('true')
    expect(link.getAttribute('aria-disabled')).toBe('true')
    await fireEvent.click(link)
    expect(onLinkClick).not.toHaveBeenCalled()
  })
})
