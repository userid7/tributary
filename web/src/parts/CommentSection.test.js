import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import { readFileSync } from 'node:fs'
import CommentSection from './CommentSection.svelte'
import { exactTime } from '../app/time.js'

const alice = { id: 1, username: 'alice', display_name: 'Alice Wong' }
const bob = { id: 2, username: 'bob', display_name: 'Bob Santoso' }
const at = Math.floor(Date.now() / 1000) - 7200

const comment = (id, over = {}) => ({
  id,
  parent_id: null,
  author: alice,
  via: null,
  html: `<p>Comment ${id}</p>`,
  markdown: `Comment ${id}`,
  created_at: at,
  edited_at: null,
  deleted: false,
  replies: [],
  ...over,
})

const threads = () => [
  comment(1, {
    replies: [
      comment(2, { parent_id: 1, author: bob, via: 'Claude Code', html: '<p>Hi <span class="mention" data-username="alice">@alice</span> and <span class="mention" data-username="carol">@carol</span></p>' }),
      comment(5, { parent_id: 1, author: bob, edited_at: at + 60 }),
    ],
  }),
  comment(3, { author: null, via: null, html: null, markdown: null, deleted: true, replies: [comment(4, { parent_id: 3, author: bob })] }),
]

const ok = { ok: true }
function show(props = {}) {
  return render(CommentSection, { props: { status: 'ready', threads: threads(), me: alice, loadingDelay: 0, ...props } })
}

describe('CommentSection', () => {
  beforeEach(() => document.body.replaceChildren())

  it('draws threads with replies, a deleted parent that keeps its replies, and the count of live comments', () => {
    show()
    expect(screen.getByRole('heading', { name: /Comments/ }).textContent).toContain('4')
    expect(screen.getByText('Comment 1')).toBeTruthy()
    expect(screen.getByText('Comment 4')).toBeTruthy()
    expect(screen.getByText('Comment deleted')).toBeTruthy()
    // The deleted comment has no name, time, body or actions of its own.
    const gone = screen.getByText('Comment deleted').closest('.item')
    expect(within(gone).queryByRole('button')).toBeNull()
    expect(screen.getByRole('textbox', { name: 'Add a comment' })).toBeTruthy()
  })

  it('shows the key mark on an agent comment, "Edited" with the exact time, and the highlighted comment', async () => {
    const { container } = show({ highlight: 2 })
    expect(screen.getByRole('button', { name: "Made by Claude Code with Bob Santoso's API key." })).toBeTruthy()
    const edited = screen.getByText('Edited')
    expect(edited.getAttribute('title')).toBeTruthy()
    expect(container.querySelector('#comment-2').getAttribute('data-highlighted')).toBe('true')
    expect(container.querySelector('#comment-1').getAttribute('data-highlighted')).toBeNull()
  })

  it('carries the date and time for print beside the relative time, switched by print.css', () => {
    const { container } = show()
    const time = container.querySelector('#comment-1 time')
    expect(time.querySelector('.time-screen').textContent).toBe('2 hours ago')
    expect(time.querySelector('.time-print').textContent).toBe(exactTime(at))
    const [screenCss, printCss] = readFileSync('src/styles/print.css', 'utf8').split('@media print') // vitest runs from web/
    expect(screenCss).toMatch(/\.time-print\s*\{\s*display: none/)
    expect(printCss).toMatch(/\.time-screen\s*\{\s*display: none/)
    expect(printCss).toMatch(/\.time-print\s*\{\s*display: inline/)
  })

  it('adds mention-you to a mention of the signed-in user and to nobody else', () => {
    const { container } = show()
    const spans = [...container.querySelectorAll('.mention')]
    expect(spans.map((s) => [s.dataset.username, s.classList.contains('mention-you')])).toEqual([
      ['alice', true],
      ['carol', false],
    ])
  })

  it('has loading, error with Load comments again, and empty states', async () => {
    const onretry = vi.fn()
    const first = show({ status: 'loading', threads: [] })
    expect(await screen.findByText('Loading comments…')).toBeTruthy()
    first.unmount()
    const second = show({ status: 'error', threads: [], onretry })
    await fireEvent.click(await screen.findByRole('button', { name: 'Load comments again' }))
    expect(onretry).toHaveBeenCalled()
    second.unmount()
    show({ threads: [] })
    expect(screen.getByPlaceholderText('Ask a question or leave a note for the next reader.')).toBeTruthy()
  })

  it('edits your own comment, keeps the text when saving fails, and closes when it works', async () => {
    const onsave = vi.fn().mockResolvedValueOnce({ ok: false }).mockResolvedValueOnce(ok)
    show({ onsave })
    expect(screen.queryByRole('button', { name: 'Edit your comment' })).toBeTruthy()
    await fireEvent.click(screen.getAllByRole('button', { name: 'Edit your comment' })[0])
    const box = screen.getByRole('textbox', { name: 'Edit your comment' })
    expect(box.value).toBe('Comment 1')
    await fireEvent.input(box, { target: { value: 'Changed' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save comment' }))
    expect(await screen.findByText('Comment not saved. Your text is kept, try again.')).toBeTruthy()
    expect(screen.getByRole('textbox', { name: 'Edit your comment' }).value).toBe('Changed')
    await fireEvent.click(screen.getByRole('button', { name: 'Save comment' }))
    await waitFor(() => expect(screen.queryByRole('textbox', { name: 'Edit your comment' })).toBeNull())
    expect(onsave).toHaveBeenLastCalledWith(expect.objectContaining({ id: 1 }), 'Changed')
  })

  it('keeps focus on the comment being edited: field on open, field on an empty save, comment after', async () => {
    const onsave = vi.fn(async () => ok)
    show({ onsave, onpost: vi.fn(async () => ok) })
    const item = document.getElementById('comment-1')
    await fireEvent.click(within(item).getByRole('button', { name: /^Edit/ }))
    const field = within(item).getByRole('textbox')
    await waitFor(() => expect(document.activeElement).toBe(field))

    await fireEvent.input(field, { target: { value: '  ' } })
    within(item).getByRole('button', { name: 'Save comment' }).focus()
    await fireEvent.click(within(item).getByRole('button', { name: 'Save comment' }))
    expect(document.activeElement).toBe(field)

    // Unchanged text closes the editor without a request, so the comment is not marked "Edited" (F18).
    await fireEvent.input(field, { target: { value: 'Comment 1' } })
    await fireEvent.click(within(item).getByRole('button', { name: 'Save comment' }))
    await waitFor(() => expect(document.activeElement).toBe(item))
    expect(within(item).queryByRole('textbox')).toBeNull()
    expect(onsave).not.toHaveBeenCalled()

    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'Add a comment' }))
  })

  it("offers no Edit on someone else's comment, even to a space admin", () => {
    show({ me: bob, isSpaceAdmin: true })
    // bob wrote comments 2, 4 and 5 and nothing else is editable by bob
    expect(screen.getAllByRole('button', { name: 'Edit your comment' })).toHaveLength(3)
  })

  it('deletes your own comment only after the inline confirm, and Cancel changes nothing', async () => {
    const ondelete = vi.fn().mockResolvedValue(ok)
    show({ ondelete })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Delete your comment' })[0])
    const strip = screen.getByRole('group')
    expect(within(strip).getByText('Delete your comment? Its replies stay, under "Comment deleted".')).toBeTruthy()
    expect(document.activeElement.textContent).toBe('Cancel')
    await fireEvent.click(within(strip).getByRole('button', { name: 'Cancel' }))
    expect(ondelete).not.toHaveBeenCalled()
    await fireEvent.click(screen.getAllByRole('button', { name: 'Delete your comment' })[0])
    await fireEvent.click(screen.getByRole('button', { name: 'Delete comment' }))
    await waitFor(() => expect(ondelete).toHaveBeenCalledWith(expect.objectContaining({ id: 1 })))
  })

  it("lets a space admin delete someone else's comment, with the admin wording; a plain member cannot", async () => {
    const ondelete = vi.fn().mockResolvedValue(ok)
    const first = show({ ondelete, me: { id: 9, username: 'zed', display_name: 'Zed' }, isSpaceAdmin: true })
    await fireEvent.click(screen.getAllByRole('button', { name: "Delete Bob Santoso's comment" })[0])
    expect(screen.getByText("Delete Bob Santoso's comment? You can do this as a space admin. This can't be undone.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Delete comment' }))
    await waitFor(() => expect(ondelete).toHaveBeenCalledWith(expect.objectContaining({ id: 2 })))
    first.unmount()
    show({ me: { id: 9, username: 'zed', display_name: 'Zed' }, isSpaceAdmin: false })
    expect(screen.queryByRole('button', { name: /^Delete/ })).toBeNull()
  })

  it('says so when a delete fails and keeps the comment', async () => {
    show({ ondelete: vi.fn().mockResolvedValue({ ok: false }) })
    await fireEvent.click(screen.getByRole('button', { name: 'Delete your comment' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Delete comment' }))
    expect(await screen.findByText('Comment not deleted. Check your connection and try again.')).toBeTruthy()
  })

  it('posts a top comment, Ctrl+Enter posts too, an empty box says why, and a failed post keeps the text', async () => {
    const onpost = vi
      .fn()
      .mockResolvedValueOnce(ok)
      .mockResolvedValueOnce({ ok: false })
      .mockResolvedValueOnce(ok)
    show({ onpost })
    const box = screen.getByRole('textbox', { name: 'Add a comment' })
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    expect(await screen.findByText('Write a comment first.')).toBeTruthy()
    expect(box.getAttribute('aria-invalid')).toBe('true')
    expect(onpost).not.toHaveBeenCalled()

    await fireEvent.input(box, { target: { value: 'First' } })
    expect(screen.queryByText('Write a comment first.')).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    await waitFor(() => expect(box.value).toBe(''))
    expect(onpost).toHaveBeenLastCalledWith(null, 'First')

    await fireEvent.input(box, { target: { value: 'Second' } })
    await fireEvent.keyDown(box, { key: 'Enter', ctrlKey: true })
    expect(await screen.findByText('Comment not posted. Your text is kept, try again.')).toBeTruthy()
    expect(box.value).toBe('Second')

    await fireEvent.keyDown(box, { key: 'Enter', ctrlKey: true })
    await waitFor(() => expect(box.value).toBe(''))
    expect(onpost).toHaveBeenCalledTimes(3)
  })

  it('replies in the thread, starts a reply to a reply with the @name, and offers Reply in this thread under a deleted comment', async () => {
    const onpost = vi.fn().mockResolvedValue(ok)
    show({ onpost })
    await fireEvent.click(screen.getByRole('button', { name: 'Reply to Alice Wong' }))
    const box = await screen.findByRole('textbox', { name: 'Reply to Alice Wong' })
    expect(box.value).toBe('')
    await fireEvent.input(box, { target: { value: 'Agreed' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Post reply' }))
    await waitFor(() => expect(onpost).toHaveBeenCalledWith(1, 'Agreed'))
    await waitFor(() => expect(screen.queryByRole('textbox', { name: 'Reply to Alice Wong' })).toBeNull())

    await fireEvent.click(screen.getAllByRole('button', { name: 'Reply to Bob Santoso' })[0])
    expect((await screen.findByRole('textbox', { name: 'Reply to Bob Santoso' })).value).toBe('@bob ')
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('textbox', { name: 'Reply to Bob Santoso' })).toBeNull()

    await fireEvent.click(screen.getByRole('button', { name: 'Reply in this thread' }))
    expect(await screen.findByRole('textbox', { name: 'Reply in this thread' })).toBeTruthy()
  })

  it('after Resolve, focus goes to the next thread first control, or to the Comments heading when there is none', async () => {
    const anchor = { quote: 'text', prefix: '', suffix: '' }
    const list = [comment(1, { anchor }), comment(2, { anchor })]
    let view
    const resolve = async (thread) => {
      await view.rerender({ threads: list.map((th) => (th.id === thread.id ? { ...th, resolved_at: at } : th.resolved_at ? th : { ...th })) })
      list.find((th) => th.id === thread.id).resolved_at = at
      return ok
    }
    view = show({ threads: list, resolvable: true, onresolve: resolve })
    const first = screen.getByText('Comment 1').closest('li')
    const second = screen.getByText('Comment 2').closest('li')
    await fireEvent.click(within(first).getByRole('button', { name: /Resolve/ }))
    await waitFor(() => expect(document.activeElement).toBe(within(second).getAllByRole('button')[0]))
    await fireEvent.click(within(second).getByRole('button', { name: /Resolve/ }))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { name: /Comments/ })))
    expect(screen.getByRole('heading', { name: /Comments/ }).getAttribute('tabindex')).toBe('-1')
  })
})
