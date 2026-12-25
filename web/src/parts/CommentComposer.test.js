import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import CommentComposer from './CommentComposer.svelte'
import { clearUploads } from '../app/uploads.svelte.js'

const me = { id: 1, username: 'alice', display_name: 'Alice Wong' }
const MB = 1024 * 1024

// Stands in for the browser's XMLHttpRequest, which the shared upload queue uses.
class FakeXhr {
  static all = []
  constructor() {
    FakeXhr.all.push(this)
    this.upload = {}
  }
  open(method, url) {
    this.url = url
  }
  setRequestHeader() {}
  send(body) {
    this.body = body
  }
  abort() {
    this.onabort?.()
  }
  progress(loaded, total) {
    this.upload.onprogress({ lengthComputable: true, loaded, total })
  }
  respond(status, body) {
    this.status = status
    this.responseText = JSON.stringify(body)
    this.onload()
  }
}

const attach = (over = {}) => ({ spaceKey: 'eng', pageId: 7, title: 'Deploys', maxBytes: 25 * MB, onattached: vi.fn(), ...over })
const fileInput = (container) => container.querySelector('input[type="file"]')
const pick = (container, ...files) => fireEvent.change(fileInput(container), { target: { files } })

describe('CommentComposer', () => {
  const realXhr = globalThis.XMLHttpRequest
  beforeEach(() => {
    document.body.replaceChildren()
    clearUploads()
    FakeXhr.all = []
    globalThis.XMLHttpRequest = FakeXhr
  })
  afterEach(() => {
    globalThis.XMLHttpRequest = realXhr
  })

  it('posts on the button and on Ctrl+Enter, says what is missing, and keeps the text when posting fails', async () => {
    const onpost = vi.fn().mockResolvedValueOnce({ ok: false }).mockResolvedValue({ ok: true })
    render(CommentComposer, { props: { label: 'Add a comment', me, onpost } })
    const box = screen.getByRole('textbox', { name: 'Add a comment' })
    await fireEvent.keyDown(box, { key: 'Enter', ctrlKey: true })
    expect(await screen.findByText('Write a comment first.')).toBeTruthy()
    await fireEvent.input(box, { target: { value: 'Hello' } })
    await fireEvent.keyDown(box, { key: 'Enter', ctrlKey: true })
    expect(await screen.findByText('Comment not posted. Your text is kept, try again.')).toBeTruthy()
    expect(box.value).toBe('Hello')
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    await waitFor(() => expect(box.value).toBe(''))
    expect(onpost).toHaveBeenCalledTimes(2)
  })

  it('shows "Posting…", ignores more clicks and makes the box read-only while it waits', async () => {
    let finish
    const onpost = vi.fn(() => new Promise((resolve) => (finish = resolve)))
    render(CommentComposer, { props: { label: 'Add a comment', me, value: 'Hi', onpost } })
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    const busy = await screen.findByRole('button', { name: 'Posting…' })
    await fireEvent.click(busy)
    expect(onpost).toHaveBeenCalledTimes(1)
    expect(screen.getByRole('textbox').readOnly).toBe(true)
    finish({ ok: true })
    await screen.findByRole('button', { name: 'Post comment' })
  })

  it('shows Attach file with the paperclip and its label for editors, and the file hint; viewers get neither', () => {
    const first = render(CommentComposer, { props: { label: 'Add a comment', me, attach: attach() } })
    expect(screen.getByRole('button', { name: 'Attach file' })).toBeTruthy()
    expect(screen.getByText('Drop or paste a file here.').className).toContain('keys-only')
    first.unmount()
    render(CommentComposer, { props: { label: 'Add a comment', me } })
    expect(screen.queryByRole('button', { name: 'Attach file' })).toBeNull()
    expect(screen.getByText('Ctrl+Enter posts.').className).toContain('keys-only')
    expect(screen.queryByText('Drop or paste a file here.')).toBeNull()
  })

  it('uploads a picked file with progress, then appends [name](url) to the text and tells the page', async () => {
    const opts = attach()
    const { container } = render(CommentComposer, { props: { label: 'Add a comment', me, value: 'See', attach: opts } })
    await pick(container, new File(['x'.repeat(2 * MB)], 'rollout plan.pdf', { type: 'application/pdf' }))
    await waitFor(() => expect(FakeXhr.all).toHaveLength(1))
    expect(FakeXhr.all[0].url).toBe('/api/spaces/eng/pages/7/attachments?filename=rollout%20plan.pdf')
    FakeXhr.all[0].progress(1 * MB, 2 * MB)
    expect(await screen.findByText('Uploading rollout plan.pdf, 1.0 of 2.0 MB')).toBeTruthy()
    const att = { id: 5, filename: 'rollout plan.pdf', url: '/files/abc/rollout%20plan.pdf' }
    FakeXhr.all[0].respond(201, att)
    await waitFor(() => expect(screen.getByRole('textbox').value).toBe('See\n[rollout plan.pdf](/files/abc/rollout%20plan.pdf)'))
    expect(screen.getByText('Attached rollout plan.pdf to this page and linked it in your comment.')).toBeTruthy()
    expect(opts.onattached).toHaveBeenCalledWith(att)
    expect(screen.queryByText(/Uploading/)).toBeNull()
  })

  it('refuses to post during an upload, names the file, and posts again once it is cancelled', async () => {
    const onpost = vi.fn().mockResolvedValue({ ok: true })
    const { container } = render(CommentComposer, { props: { label: 'Add a comment', me, value: 'Text', attach: attach(), onpost } })
    await pick(container, new File(['abc'], 'a.pdf'))
    await screen.findByText(/Uploading a\.pdf/)
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    expect(await screen.findByText('Wait for a.pdf to finish uploading, or cancel it.')).toBeTruthy()
    expect(onpost).not.toHaveBeenCalled()
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel upload' }))
    expect(screen.queryByText(/Uploading a\.pdf/)).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    await waitFor(() => expect(onpost).toHaveBeenCalledWith('Text'))
  })

  it('says a file is too large before sending it, and offers Try again when an upload fails', async () => {
    const { container } = render(CommentComposer, { props: { label: 'Add a comment', me, attach: attach({ maxBytes: 10 }) } })
    await pick(container, new File(['x'.repeat(40)], 'big.bin'))
    expect(await screen.findByText('Not attached: big.bin is 40 B.')).toBeTruthy()
    expect(screen.getByText(/Your comment is kept; share a link to the file instead/)).toBeTruthy()
    expect(FakeXhr.all).toHaveLength(0)
    await fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
    expect(screen.queryByText(/Not attached/)).toBeNull()

    await pick(container, new File(['abc'], 'b.txt'))
    await waitFor(() => expect(FakeXhr.all).toHaveLength(1))
    FakeXhr.all[0].respond(500, { code: 'x', message: 'x' })
    expect(await screen.findByText("Couldn't upload b.txt.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await waitFor(() => expect(FakeXhr.all).toHaveLength(2))
  })

  it('takes a dropped file and a pasted file for editors', async () => {
    const { container } = render(CommentComposer, { props: { label: 'Add a comment', me, attach: attach() } })
    const box = screen.getByRole('textbox')
    await fireEvent.drop(box, { dataTransfer: { files: [new File(['a'], 'dropped.png')], types: ['Files'] } })
    await waitFor(() => expect(FakeXhr.all).toHaveLength(1))
    await fireEvent.paste(box, { clipboardData: { files: [new File(['b'], 'pasted.png')], items: [] } })
    await waitFor(() => expect(FakeXhr.all).toHaveLength(2))
    expect(container.querySelectorAll('progress')).toHaveLength(2)
  })

  it("stops a viewer's drop, uploads nothing and says viewers can't attach files", async () => {
    render(CommentComposer, { props: { label: 'Add a comment', me, value: 'Mine' } })
    const box = screen.getByRole('textbox')
    const drop = new Event('drop', { bubbles: true, cancelable: true })
    Object.defineProperty(drop, 'dataTransfer', { value: { files: [new File(['a'], 'x.png')], types: ['Files'] } })
    box.dispatchEvent(drop)
    expect(drop.defaultPrevented).toBe(true)
    expect(await screen.findByText("Viewers can't attach files to this page. Your comment is kept.")).toBeTruthy()
    expect(FakeXhr.all).toHaveLength(0)
    expect(box.value).toBe('Mine')
  })

  describe('the @ picker', () => {
    const cara = { username: 'cara', display_name: 'Cara Putri', can_see: true }
    const bayu = { username: 'bayu', display_name: 'Bayu Santoso', can_see: true }
    const ayu = { username: 'ayu', display_name: 'Ayu Pratiwi', can_see: false }
    const lookup = (people = [cara, bayu, ayu]) => ({ search: vi.fn(async () => ({ ok: true, people })), spaceName: 'Engineering' })
    const type = async (box, text) => {
      box.value = text
      box.setSelectionRange(text.length, text.length)
      await fireEvent.input(box)
    }

    it('lists people who can see the space first, then those who cannot under "Can\'t see <space>"', async () => {
      const people = lookup()
      render(CommentComposer, { props: { label: 'Add a comment', me, people } })
      await type(screen.getByRole('textbox'), 'Thanks @')
      const list = await screen.findByRole('listbox', { name: 'People to mention' })
      expect(people.search).toHaveBeenCalledWith('')
      const rows = within(list).getAllByRole('option')
      expect(rows.map((r) => r.querySelector('.label').textContent)).toEqual(['Cara Putri', 'Bayu Santoso', 'Ayu Pratiwi'])
      expect(within(list).getByText("Can't see Engineering")).toBeTruthy()
      expect(within(list).getByText("They won't be notified, because they have no role in this space.")).toBeTruthy()
      expect(within(list).getByText('@cara')).toBeTruthy()
    })

    it('asks again as the name grows, and moves with the arrow keys, then inserts "@username " on Enter', async () => {
      const people = lookup([cara, bayu])
      render(CommentComposer, { props: { label: 'Add a comment', me, people } })
      const box = screen.getByRole('textbox')
      await type(box, 'cc @ca')
      await screen.findByRole('listbox')
      expect(people.search).toHaveBeenLastCalledWith('ca')
      expect(box.getAttribute('aria-activedescendant')).toMatch(/-0$/)
      await fireEvent.keyDown(box, { key: 'ArrowDown' })
      expect(box.getAttribute('aria-activedescendant')).toMatch(/-1$/)
      expect(screen.getAllByRole('option')[1].getAttribute('aria-selected')).toBe('true')
      await fireEvent.keyDown(box, { key: 'ArrowUp' })
      await fireEvent.keyDown(box, { key: 'ArrowUp' })
      expect(box.getAttribute('aria-activedescendant')).toMatch(/-1$/) // wraps
      await fireEvent.keyDown(box, { key: 'Enter' })
      expect(box.value).toBe('cc @bayu ')
      await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
    })

    it('inserts on a click, and Tab picks too', async () => {
      render(CommentComposer, { props: { label: 'Add a comment', me, people: lookup([cara, bayu]) } })
      const box = screen.getByRole('textbox')
      await type(box, '@c')
      await fireEvent.click(await screen.findByRole('option', { name: /Cara Putri/ }))
      expect(box.value).toBe('@cara ')
      await type(box, '@cara and @b')
      await screen.findByRole('listbox')
      await fireEvent.keyDown(box, { key: 'Tab' })
      expect(box.value).toBe('@cara and @cara ')
    })

    it('closes on Escape and keeps what was typed, and ignores an @ inside a word', async () => {
      const people = lookup()
      render(CommentComposer, { props: { label: 'Add a comment', me, people } })
      const box = screen.getByRole('textbox')
      await type(box, 'mail me at a@b')
      expect(people.search).not.toHaveBeenCalled()
      await type(box, 'hi @ca')
      await screen.findByRole('listbox')
      await fireEvent.keyDown(box, { key: 'Escape' })
      expect(screen.queryByRole('listbox')).toBeNull()
      expect(box.value).toBe('hi @ca')
    })

    it('says so when nobody matches, and when the people cannot be loaded', async () => {
      const first = render(CommentComposer, { props: { label: 'Add a comment', me, people: lookup([]) } })
      await type(screen.getByRole('textbox'), '@zz')
      expect(await screen.findByText('No one called "zz". Check the spelling, or keep typing.')).toBeTruthy()
      first.unmount()
      render(CommentComposer, { props: { label: 'Add a comment', me, people: { search: async () => ({ ok: false, people: [] }), spaceName: 'Engineering' } } })
      await type(screen.getByRole('textbox'), '@a')
      expect(await screen.findByText("Couldn't load people. Keep typing to try again, or finish the name yourself.")).toBeTruthy()
    })

    it('shows "Finding people…" when the answer takes more than 300 ms', async () => {
      render(CommentComposer, { props: { label: 'Add a comment', me, people: { search: () => new Promise(() => {}), spaceName: 'Engineering' } } })
      await type(screen.getByRole('textbox'), '@a')
      expect(screen.queryByText('Finding people…')).toBeNull()
      expect(await screen.findByText('Finding people…')).toBeTruthy()
    })

    it("warns under the box when you pick someone who cannot see the space, until the @name is gone", async () => {
      render(CommentComposer, { props: { label: 'Add a comment', me, people: lookup([ayu]) } })
      const box = screen.getByRole('textbox')
      await type(box, '@ay')
      await fireEvent.click(await screen.findByRole('option', { name: /Ayu Pratiwi/ }))
      expect(
        await screen.findByText("@ayu can't see Engineering, so Ayu Pratiwi won't get a notification. Ask a space admin to add them, or post without them."),
      ).toBeTruthy()
      await fireEvent.input(box, { target: { value: 'never mind' } })
      await waitFor(() => expect(screen.queryByText(/won't get a notification/)).toBeNull())
    })

    it('has no picker at all without a people lookup', async () => {
      render(CommentComposer, { props: { label: 'Add a comment', me } })
      await type(screen.getByRole('textbox'), '@a')
      expect(screen.queryByRole('listbox')).toBeNull()
    })
  })
})
