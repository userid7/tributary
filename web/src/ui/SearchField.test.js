import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import SearchField from './SearchField.svelte'

describe('SearchField', () => {
  it('renders a labelled search input, placeholder, and Kbd shortcut hint', () => {
    const { container } = render(SearchField, {
      label: 'Search pages',
      placeholder: 'Search pages',
      shortcut: '/',
    })

    const input = screen.getByRole('searchbox', { name: 'Search pages' })
    expect(input.getAttribute('placeholder')).toBe('Search pages')
    expect(screen.getByLabelText('Search pages')).toBe(input)

    const kbd = container.querySelector('kbd')
    expect(kbd).toBeTruthy()
    expect(kbd.textContent).toBe('/')
  })

  it('omits Kbd hint when shortcut is empty', () => {
    const { container } = render(SearchField, {
      label: 'Search pages',
      shortcut: '',
    })
    expect(container.querySelector('kbd')).toBeNull()
  })

  it('fires oninput on typing, onsubmit on Enter, and clears on Escape', async () => {
    const oninput = vi.fn()
    const onsubmit = vi.fn()
    render(SearchField, {
      label: 'Search pages',
      value: '',
      oninput,
      onsubmit,
    })

    const input = screen.getByRole('searchbox', { name: 'Search pages' })
    await fireEvent.input(input, { target: { value: 'deploy' } })
    expect(input.value).toBe('deploy')
    expect(oninput).toHaveBeenCalledTimes(1)

    await fireEvent.keyDown(input, { key: 'Enter' })
    expect(onsubmit).toHaveBeenCalledTimes(1)
    expect(onsubmit).toHaveBeenCalledWith('deploy')

    await fireEvent.keyDown(input, { key: 'Escape' })
    expect(input.value).toBe('')
    expect(oninput).toHaveBeenCalledTimes(2)
  })
})
