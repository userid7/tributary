import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import Editor from './Editor.svelte'
import { toolbar } from '../app/strings/editor.js'
import { attachments as t } from '../app/strings/attachments.js'
import { clearUploads } from '../app/uploads.svelte.js'
import { session } from '../app/session.svelte.js'

const png = { id: 1, filename: 'shot.png', mime: 'image/png', size: 2048, url: '/files/a/shot.png', uploaded_by: { display_name: 'Rina' } }
const pdf = { id: 2, filename: 'plan.pdf', mime: 'application/pdf', size: 4096, url: '/files/b/plan.pdf', uploaded_by: { display_name: 'Bayu' } }
const attach = { spaceKey: 'eng', pageId: 7, title: 'Release checklist', files: [png, pdf] }

let xhrs = []
class FakeXhr {
  constructor() {
    this.upload = {}
    xhrs.push(this)
  }
  open(method, url) {
    this.method = method
    this.url = url
  }
  setRequestHeader() {}
  send(body) {
    this.body = body
  }
  abort() {
    this.onabort?.()
  }
  finish(status, json) {
    this.status = status
    this.responseText = JSON.stringify(json)
    this.onload()
  }
}

async function open(markdown = 'hello world', props = { attach }) {
  const r = render(Editor, { markdown, labels: toolbar, ...props })
  const surface = await waitFor(() => {
    const el = document.querySelector('.ProseMirror')
    if (!el) throw new Error('editor not mounted')
    return el
  }, { timeout: 15000 })
  return { ...r, editor: surface.editor, view: surface.editor.view }
}

const upload = (name, size = 10) => {
  const file = new File(['x'], name, { type: 'image/png' })
  Object.defineProperty(file, 'size', { value: size })
  return file
}

describe('Editor attachments', () => {
  beforeEach(() => {
    clearUploads()
    xhrs = []
    session.maxUploadBytes = 1024
    vi.stubGlobal('XMLHttpRequest', FakeXhr)
  })
  afterEach(() => vi.unstubAllGlobals())

  it('Insert in page puts an image at the cursor for a picture', async () => {
    const { component, editor } = await open('hello world')
    editor.commands.setTextSelection(6)
    await fireEvent.click(screen.getByRole('button', { name: 'Insert shot.png in the page' }))
    expect(component.getMarkdown().trim()).toBe('hello![shot.png](/files/a/shot.png) world')
  })

  it('Insert in page puts a link with the file name for a PDF', async () => {
    const { component, editor } = await open('hello world')
    editor.commands.setTextSelection(6)
    await fireEvent.click(screen.getByRole('button', { name: 'Insert plan.pdf in the page' }))
    expect(component.getMarkdown().trim()).toBe('hello[plan.pdf](/files/b/plan.pdf) world')
  })

  it('Insert in page goes to the end when the cursor was never placed', async () => {
    const { component } = await open('first\n\nsecond')
    await fireEvent.click(screen.getByRole('button', { name: 'Insert plan.pdf in the page' }))
    expect(component.getMarkdown().trim()).toBe('first\n\nsecond\n\n[plan.pdf](/files/b/plan.pdf)')
  })

  it('Attach file is off on a page with no id yet, and says why', async () => {
    await open('hi', {})
    expect(screen.getByRole('button', { name: toolbar.attachFile }).disabled).toBe(true)
    expect(screen.getByText(t.unsavedPageHint)).toBeTruthy()
  })

  it('Attach file opens the picker; the chosen file uploads behind a placeholder', async () => {
    const { container } = await open('hi')
    const input = container.querySelector('input[type="file"]')
    const click = vi.spyOn(input, 'click')
    await fireEvent.click(screen.getByRole('button', { name: toolbar.attachFile }))
    expect(click).toHaveBeenCalled()
    await fireEvent.change(input, { target: { files: [upload('big.png')] } })
    expect(xhrs).toHaveLength(1)
    expect(xhrs[0].url).toBe('/api/spaces/eng/pages/7/attachments?filename=big.png')
    expect(document.querySelector('.upload-node progress')).toBeTruthy()
  })

  it('a pasted file goes to the queue and is not pasted as text', async () => {
    const { view } = await open('hi')
    const event = new Event('paste', { cancelable: true })
    event.clipboardData = { files: [upload('clip.png')] }
    const handled = view.someProp('handlePaste', (f) => f(view, event))
    expect(handled).toBe(true)
    expect(event.defaultPrevented).toBe(true)
    expect(xhrs).toHaveLength(1)
  })

  it('a dropped file is queued with the drop look shown first', async () => {
    const { container } = await open('hi')
    const region = container.querySelector('.drop-region')
    const dataTransfer = { files: [upload('dropped.png')], types: ['Files'] }
    await fireEvent.dragEnter(region, { dataTransfer })
    expect(screen.getByText(t.dropTitle('Release checklist'))).toBeTruthy()
    await fireEvent.drop(region, { dataTransfer })
    expect(xhrs).toHaveLength(1)
    expect(screen.queryByText(t.dropTitle('Release checklist'))).toBeNull()
  })

  it('placeholder: progress, then the image replaces it when the upload is done', async () => {
    const { component, container } = await open('hi')
    const input = container.querySelector('input[type="file"]')
    await fireEvent.change(input, { target: { files: [upload('shot.png', 100)] } })
    xhrs[0].upload.onprogress({ lengthComputable: true, loaded: 50, total: 100 })
    await waitFor(() => expect(document.querySelector('.upload-node progress').getAttribute('aria-valuenow')).toBe('50'))
    expect(component.getMarkdown()).not.toContain('shot.png')
    expect(component.pendingUpload()).toBe('shot.png') // the edit page refuses to save while this is set
    xhrs[0].finish(201, { ...png })
    await waitFor(() => expect(document.querySelector('.upload-node')).toBeNull())
    expect(component.pendingUpload()).toBe('')
    expect(component.getMarkdown()).toContain('![shot.png](/files/a/shot.png)')
    // the new file also shows in the list under the editor without a reload
    await waitFor(() => expect(screen.getAllByRole('button', { name: 'Insert shot.png in the page' })).toHaveLength(1))
  })

  it('placeholder: failed shows Try again and Remove; Try again sends again; Remove takes it out', async () => {
    const { container } = await open('hi')
    await fireEvent.change(container.querySelector('input[type="file"]'), { target: { files: [upload('shot.png')] } })
    xhrs[0].onerror()
    await waitFor(() => screen.getByText(t.editorFailedBody, { exact: false }))
    await fireEvent.click(screen.getByRole('button', { name: t.retry }))
    expect(xhrs).toHaveLength(2)
    xhrs[1].onerror()
    await waitFor(() => screen.getByRole('button', { name: t.remove }))
    await fireEvent.click(screen.getByRole('button', { name: t.remove }))
    await waitFor(() => expect(document.querySelector('.upload-node')).toBeNull())
  })

  it('placeholder: too large is refused before sending and only offers Remove', async () => {
    const { container } = await open('hi')
    await fireEvent.change(container.querySelector('input[type="file"]'), { target: { files: [upload('huge.png', 5000)] } })
    expect(xhrs).toHaveLength(0)
    await waitFor(() => screen.getByText('Not attached: huge.png is 5 KB.'))
    expect(screen.queryByRole('button', { name: t.retry })).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: t.remove }))
    await waitFor(() => expect(document.querySelector('.upload-node')).toBeNull())
  })

  it('placeholder: Cancel upload aborts and takes the block out', async () => {
    const { container, component } = await open('hi')
    await fireEvent.change(container.querySelector('input[type="file"]'), { target: { files: [upload('shot.png')] } })
    await fireEvent.click(screen.getByRole('button', { name: t.cancelUpload }))
    await waitFor(() => expect(document.querySelector('.upload-node')).toBeNull())
    expect(component.getMarkdown().trim()).toBe('hi')
  })
})
