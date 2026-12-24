import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import PeoplePicker from './PeoplePicker.svelte'
import PeoplePickerHost from './PeoplePicker.test.host.svelte'

const rina = { username: 'rina', display_name: 'Rina Putri' }
const bayu = { username: 'bayu', display_name: 'Bayu Santoso' }

const found = (people) => vi.fn(async () => ({ ok: true, people }))

async function type(text) {
  const field = screen.getByRole('combobox', { name: 'Username' })
  await fireEvent.input(field, { target: { value: text } })
  return field
}

describe('PeoplePicker', () => {
  it('is a combobox that points at the highlighted row and counts the results for a screen reader', async () => {
    render(PeoplePicker, { label: 'Username', search: found([rina, bayu]) })
    const field = await type('a')
    const list = await screen.findByRole('listbox', { name: 'People' })
    expect(field.getAttribute('aria-expanded')).toBe('true')
    expect(field.getAttribute('aria-controls')).toBe(list.id)
    expect(field.getAttribute('aria-activedescendant')).toBe(`${list.id}-0`)
    expect(screen.getByRole('status').textContent).toBe('2 people found')
    await fireEvent.keyDown(field, { key: 'ArrowDown' })
    expect(field.getAttribute('aria-activedescendant')).toBe(`${list.id}-1`)
    await fireEvent.keyDown(field, { key: 'ArrowDown' })
    expect(field.getAttribute('aria-activedescendant')).toBe(`${list.id}-0`)
  })

  it('picks the highlighted row with Enter, fills the field with the username and closes the list', async () => {
    const onpick = vi.fn()
    render(PeoplePicker, { label: 'Username', search: found([rina, bayu]), onpick })
    const field = await type('ra')
    await screen.findByRole('listbox')
    await fireEvent.keyDown(field, { key: 'ArrowDown' })
    await fireEvent.keyDown(field, { key: 'Enter' })
    expect(onpick).toHaveBeenCalledWith(bayu)
    expect(field.value).toBe('bayu')
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.getAttribute('aria-expanded')).toBe('false')
  })

  it('picks with a click', async () => {
    render(PeoplePicker, { label: 'Username', search: found([rina, bayu]) })
    const field = await type('a')
    await fireEvent.click(await screen.findByRole('option', { name: /Rina Putri/ }))
    expect(field.value).toBe('rina')
  })

  it('lets Enter submit the form when the text is already an exact username', async () => {
    const onsubmit = vi.fn((e) => e.preventDefault())
    render(PeoplePickerHost, { search: found([bayu, rina]), onsubmit })
    const field = await type('RINA')
    await screen.findByRole('listbox')
    // The exact match is the highlighted row even though it is second.
    expect(field.getAttribute('aria-activedescendant')).toMatch(/-1$/)
    await fireEvent.keyDown(field, { key: 'Enter' })
    expect(field.value).toBe('RINA')
    await fireEvent.submit(field.form)
    expect(onsubmit).toHaveBeenCalledTimes(1)
  })

  it('closes on Escape without clearing the text, and when focus leaves', async () => {
    render(PeoplePicker, { label: 'Username', search: found([rina]) })
    const field = await type('ri')
    await screen.findByRole('listbox')
    await fireEvent.keyDown(field, { key: 'Escape' })
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(field.value).toBe('ri')
    await type('rin')
    await screen.findByRole('listbox')
    await fireEvent.focusOut(field)
    expect(screen.queryByRole('listbox')).toBeNull()
  })

  it('says so when nobody matches, while loading, and when the search fails', async () => {
    const a = render(PeoplePicker, { label: 'Username', search: found([]) })
    await type('zz')
    expect((await screen.findByText(/No one matches "zz"/)).textContent).toContain('exact username')
    a.unmount()
    const b = render(PeoplePicker, { label: 'Username', search: () => new Promise(() => {}) })
    await type('a')
    expect(screen.getByText('Finding people…')).toBeTruthy()
    b.unmount()
    render(PeoplePicker, { label: 'Username', search: vi.fn(async () => ({ ok: false, people: [] })) })
    await type('a')
    expect((await screen.findByRole('alert')).textContent).toContain("Couldn't search people")
  })

  it('ignores an answer that arrives after the text changed', async () => {
    const answers = new Map()
    const search = (q) => new Promise((resolve) => answers.set(q, resolve))
    render(PeoplePicker, { label: 'Username', search })
    await type('r')
    await type('ri')
    answers.get('ri')({ ok: true, people: [rina] })
    await screen.findByRole('option', { name: /Rina Putri/ })
    answers.get('r')({ ok: true, people: [bayu] })
    await waitFor(() => expect(screen.queryByRole('option', { name: /Bayu/ })).toBeNull())
    expect(screen.getAllByRole('option')).toHaveLength(1)
  })

  it('shows no list for a blank field', async () => {
    const search = found([rina])
    render(PeoplePicker, { label: 'Username', search })
    await type('  ')
    expect(search).not.toHaveBeenCalled()
    expect(screen.queryByRole('listbox')).toBeNull()
  })
})
