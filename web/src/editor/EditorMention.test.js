import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import Editor from './Editor.svelte'
import { toolbar } from '../app/strings/editor.js'

const cara = { username: 'cara', display_name: 'Cara Putri', can_see: true }
const bayu = { username: 'bayu', display_name: 'Bayu Santoso', can_see: true }
const ayu = { username: 'ayu', display_name: 'Ayu Pratiwi', can_see: false }

async function open(people = [cara, bayu, ayu], markdown = 'hello ') {
  const mentions = { search: vi.fn(async () => ({ ok: true, people })), spaceName: 'Engineering' }
  const r = render(Editor, { markdown, labels: toolbar, mentions })
  const surface = await waitFor(
    () => {
      const el = document.querySelector('.ProseMirror')
      if (!el) throw new Error('editor not mounted')
      return el
    },
    { timeout: 15000 },
  )
  return { ...r, mentions, surface, editor: surface.editor }
}

// Types at the end of the text, the way a person would.
const typeAt = (editor, text) => editor.chain().focus('end').insertContent(text).run()

describe('Editor @ picker', () => {
  it('opens on @, lists people who can see the space first and the rest under "Can\'t see <space>"', async () => {
    const { editor, mentions } = await open()
    typeAt(editor, '@')
    const list = await screen.findByRole('listbox', { name: 'People to mention' })
    expect(mentions.search).toHaveBeenCalledWith('')
    expect(within(list).getAllByRole('option')).toHaveLength(3)
    expect(within(list).getByText("Can't see Engineering")).toBeTruthy()
  })

  it('moves with the arrow keys and inserts "@username " on Enter, which saves as plain Markdown', async () => {
    const { editor, surface } = await open([cara, bayu])
    typeAt(editor, '@ca')
    await screen.findByRole('listbox')
    expect(surface.getAttribute('aria-activedescendant')).toMatch(/-0$/)
    await fireEvent.keyDown(surface, { key: 'ArrowDown' })
    expect(surface.getAttribute('aria-activedescendant')).toMatch(/-1$/)
    await fireEvent.keyDown(surface, { key: 'Enter' })
    await waitFor(() => expect(editor.getMarkdown().trim()).toBe('hello @bayu'))
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
  })

  it('picks with a click, closes on Escape, and stays out of code and words', async () => {
    const { editor, surface, mentions } = await open([cara])
    typeAt(editor, 'mail a@b')
    expect(mentions.search).not.toHaveBeenCalled()
    typeAt(editor, ' @c')
    await screen.findByRole('listbox')
    await fireEvent.keyDown(surface, { key: 'Escape' })
    expect(screen.queryByRole('listbox')).toBeNull()
    typeAt(editor, 'a') // same @ word: stays closed
    expect(screen.queryByRole('listbox')).toBeNull()
    typeAt(editor, ' @')
    await fireEvent.click(await screen.findByRole('option', { name: /Cara Putri/ }))
    await waitFor(() => expect(editor.getMarkdown()).toContain('@cara'))

    editor.chain().focus('end').toggleCode().insertContent('@x').run()
    expect(mentions.search).toHaveBeenLastCalledWith('')
    expect(mentions.search).toHaveBeenCalledTimes(3) // @c, @ca, @: nothing was asked for the @x inside code
  })

  it('warns under the editor about a person who cannot see the space, until the @name is gone', async () => {
    const { editor } = await open([ayu])
    typeAt(editor, '@ay')
    await fireEvent.click(await screen.findByRole('option', { name: /Ayu Pratiwi/ }))
    expect(
      await screen.findByText("@ayu can't see Engineering, so Ayu Pratiwi won't get a notification when you save. Ask a space admin to add them, or save without them."),
    ).toBeTruthy()
    editor.commands.setContent('gone', { contentType: 'markdown' })
    await waitFor(() => expect(screen.queryByText(/won't get a notification/)).toBeNull())
  })

  it('does nothing without a people lookup', async () => {
    const r = render(Editor, { markdown: 'x', labels: toolbar })
    const surface = await waitFor(() => {
      const el = document.querySelector('.ProseMirror')
      if (!el) throw new Error('not mounted')
      return el
    }, { timeout: 15000 })
    surface.editor.chain().focus('end').insertContent('@a').run()
    expect(screen.queryByRole('listbox')).toBeNull()
    r.unmount()
  })
})
