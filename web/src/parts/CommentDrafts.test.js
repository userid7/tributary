import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import CommentSection from './CommentSection.svelte'
import { route, go } from '../app/router.svelte.js'
import { readDraft, writeDraft } from '../app/drafts.js'

const alice = { id: 1, username: 'alice', display_name: 'Alice Wong' }
const bob = { id: 2, username: 'bob', display_name: 'Bob Santoso' }
const at = Math.floor(Date.now() / 1000) - 7200
const HOUR = 60 * 60 * 1000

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
const threads = () => [comment(1, { replies: [comment(2, { parent_id: 1, author: bob })] })]

function show(props = {}) {
  return render(CommentSection, {
    props: { status: 'ready', threads: threads(), me: alice, loadingDelay: 0, draftBase: '7', onpost: async () => ({ ok: true }), onsave: async () => ({ ok: true }), ...props },
  })
}
const addBox = () => screen.getByRole('textbox', { name: 'Add a comment' })
const question = () => screen.findByRole('dialog', { name: 'Leave without saving?' })

describe('Comment drafts', () => {
  beforeEach(() => {
    localStorage.clear()
    document.body.replaceChildren()
    history.replaceState(null, '', '/s/eng/p/7-deploys')
    route.path = '/s/eng/p/7-deploys'
  })

  it('a new comment is kept as a draft, comes back after a reload, and is gone once posted', async () => {
    const first = show()
    await fireEvent.input(addBox(), { target: { value: 'Half a thought' } })
    await waitFor(() => expect(readDraft('alice', 'comment', '7:new')).toMatchObject({ text: 'Half a thought' }), { timeout: 4000 })
    first.unmount() // the page was closed

    const onpost = vi.fn(async () => ({ ok: true }))
    show({ onpost })
    expect(screen.getByText(/You have unsaved changes from/)).toBeTruthy()
    expect(addBox().value).toBe('')
    await fireEvent.click(screen.getByRole('button', { name: 'Restore' }))
    expect(addBox().value).toBe('Half a thought')
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    await waitFor(() => expect(onpost).toHaveBeenCalledWith(null, 'Half a thought'))
    await waitFor(() => expect(addBox().value).toBe(''))
    expect(readDraft('alice', 'comment', '7:new')).toBeNull()
  })

  it('Discard removes the draft; one user does not see another user\u2019s draft', async () => {
    writeDraft('alice', 'comment', '7:new', { text: 'Mine' }, Date.now() - 2 * HOUR)
    writeDraft('bob', 'comment', '7:new', { text: 'Not yours' })
    show()
    expect(screen.getByText('You have unsaved changes from 2 hours ago.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Discard' }))
    expect(readDraft('alice', 'comment', '7:new')).toBeNull()
    expect(readDraft('bob', 'comment', '7:new')).not.toBeNull()
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
  })

  it('a draft that equals what is in the box is not offered', () => {
    writeDraft('alice', 'comment', '7:new', { text: '' })
    show()
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
    expect(readDraft('alice', 'comment', '7:new')).toBeNull()
  })

  it('typed text makes leaving ask; an empty box does not', async () => {
    show()
    go('/s/eng')
    expect(route.path).toBe('/s/eng')
    route.path = '/s/eng/p/7-deploys'
    history.replaceState(null, '', '/s/eng/p/7-deploys')
    await fireEvent.input(addBox(), { target: { value: 'Typed' } })
    go('/s/eng')
    await question()
    expect(route.path).toBe('/s/eng/p/7-deploys')
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    expect(addBox().value).toBe('Typed')
  })

  it('a reply is its own draft; its @name alone is not work, Cancel asks once there is more', async () => {
    show()
    await fireEvent.click(screen.getAllByRole('button', { name: /Reply to Bob/ })[0])
    const box = screen.getByRole('textbox', { name: 'Reply to Bob Santoso' })
    expect(box.value).toBe('@bob ')
    const cancel = screen.getByRole('button', { name: 'Cancel' })
    await fireEvent.click(cancel)
    expect(screen.queryByRole('textbox', { name: 'Reply to Bob Santoso' })).toBeNull()

    await fireEvent.click(screen.getAllByRole('button', { name: /Reply to Bob/ })[0])
    await fireEvent.input(screen.getByRole('textbox', { name: 'Reply to Bob Santoso' }), { target: { value: '@bob thanks, will do' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await question()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    expect(screen.getByRole('textbox', { name: 'Reply to Bob Santoso' }).value).toBe('@bob thanks, will do')
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await question()
    await fireEvent.click(screen.getByRole('button', { name: 'Leave' }))
    await waitFor(() => expect(screen.queryByRole('textbox', { name: 'Reply to Bob Santoso' })).toBeNull())
    // Left, not lost: the draft is on this device under the parent comment.
    await waitFor(() => expect(readDraft('alice', 'comment', '7:1')).toMatchObject({ text: '@bob thanks, will do' }))

    await fireEvent.click(screen.getAllByRole('button', { name: /Reply to Bob/ })[0])
    expect(screen.getByRole('textbox', { name: 'Reply to Bob Santoso' }).value).toBe('@bob ')
    await fireEvent.click(screen.getByRole('button', { name: 'Restore' }))
    expect(screen.getByRole('textbox', { name: 'Reply to Bob Santoso' }).value).toBe('@bob thanks, will do')
  })

  it('an edit is its own draft under edit-<comment id>, offered again, and removed by the save', async () => {
    const onsave = vi.fn(async () => ({ ok: true }))
    const first = show({ onsave })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Edit your comment' })[0])
    const box = screen.getByRole('textbox', { name: 'Edit your comment' })
    await fireEvent.input(box, { target: { value: 'Comment 1, edited' } })
    await waitFor(() => expect(readDraft('alice', 'comment', '7:edit-1')).toMatchObject({ text: 'Comment 1, edited' }), { timeout: 4000 })
    // Cancel asks, and Leave keeps the draft.
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await question()
    await fireEvent.click(screen.getByRole('button', { name: 'Leave' }))
    await waitFor(() => expect(screen.queryByRole('textbox', { name: 'Edit your comment' })).toBeNull())
    first.unmount()

    show({ onsave })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Edit your comment' })[0])
    expect(screen.getByText(/You have unsaved changes from/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Restore' }))
    expect(screen.getByRole('textbox', { name: 'Edit your comment' }).value).toBe('Comment 1, edited')
    await fireEvent.click(screen.getByRole('button', { name: 'Save comment' }))
    await waitFor(() => expect(onsave).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }), 'Comment 1, edited'))
    await waitFor(() => expect(readDraft('alice', 'comment', '7:edit-1')).toBeNull())
  })

  it('an unchanged edit cancels without asking', async () => {
    show()
    await fireEvent.click(screen.getAllByRole('button', { name: 'Edit your comment' })[0])
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.queryByRole('textbox', { name: 'Edit your comment' })).toBeNull()
  })

  it('without a draftBase (the Showcase) there are no drafts and no guard', async () => {
    show({ draftBase: undefined })
    await fireEvent.input(addBox(), { target: { value: 'Typed' } })
    go('/s/eng')
    expect(route.path).toBe('/s/eng')
    expect(localStorage.length).toBe(0)
  })
})
