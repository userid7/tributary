import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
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
    expect(screen.getByText(/Attach a file, or drop or paste one here/)).toBeTruthy()
    first.unmount()
    render(CommentComposer, { props: { label: 'Add a comment', me } })
    expect(screen.queryByRole('button', { name: 'Attach file' })).toBeNull()
    expect(screen.getByText('Markdown works. Type @ to mention someone. Ctrl+Enter posts.')).toBeTruthy()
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
})
