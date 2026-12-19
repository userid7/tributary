import { describe, it, expect, beforeEach, vi } from 'vitest'
import {
  enqueueFiles,
  uploadsFor,
  getUpload,
  subscribeUpload,
  onUploaded,
  cancelUpload,
  retryUpload,
  dismissUpload,
  clearUploads,
} from './uploads.svelte.js'
import { session } from './session.svelte.js'

function createFakeXhrFactory() {
  const sent = []
  const factory = () => {
    const xhr = {
      method: null,
      url: null,
      headers: {},
      body: null,
      status: 0,
      responseText: '',
      aborted: false,
      upload: { onprogress: null },
      onload: null,
      onerror: null,
      onabort: null,
      open(method, url) {
        this.method = method
        this.url = url
      },
      setRequestHeader(k, v) {
        this.headers[k] = v
      },
      send(body) {
        this.body = body
        sent.push(this)
      },
      abort() {
        this.aborted = true
        this.onabort?.()
      },
    }
    return xhr
  }
  return { factory, sent }
}

describe('uploads queue', () => {
  beforeEach(() => {
    clearUploads()
    session.maxUploadBytes = 1024
  })

  it('sends raw file via XHR with CSRF header, tracks progress, and resolves on done', () => {
    const { factory, sent } = createFakeXhrFactory()
    const file = new File(['hello'], 'notes 1.txt', { type: 'text/plain' })
    const events = []
    const pageDone = vi.fn()
    const unsubPage = onUploaded('eng', 7, pageDone)

    const [created] = enqueueFiles('eng', 7, [file], { xhrFactory: factory })
    expect(created.state).toBe('uploading')
    expect(created.name).toBe('notes 1.txt')

    const unsubItem = subscribeUpload(created.id, (u) => events.push(u))

    expect(sent).toHaveLength(1)
    const xhr = sent[0]
    expect(xhr.method).toBe('POST')
    expect(xhr.url).toBe('/api/spaces/eng/pages/7/attachments?filename=notes%201.txt')
    expect(xhr.headers['X-Requested-With']).toBe('tributary')
    expect(xhr.body).toBe(file)

    xhr.upload.onprogress({ lengthComputable: true, loaded: 3, total: 5 })
    expect(getUpload(created.id).loaded).toBe(3)
    expect(uploadsFor('eng', 7)[0].loaded).toBe(3)

    const attachment = {
      id: 11,
      filename: 'notes 1.txt',
      mime: 'text/plain',
      size: 5,
      url: '/files/abc/notes%201.txt',
      uploaded_by: { id: 1, username: 'alice', display_name: 'Alice' },
      via: null,
      created_at: 1000,
    }
    xhr.status = 201
    xhr.responseText = JSON.stringify(attachment)
    xhr.onload()

    expect(getUpload(created.id).state).toBe('done')
    expect(getUpload(created.id).attachment).toEqual(attachment)
    expect(uploadsFor('eng', 7)).toHaveLength(0)
    expect(pageDone).toHaveBeenCalledWith(attachment, expect.objectContaining({ id: created.id, state: 'done' }))
    expect(events.map((e) => e.state)).toEqual(['uploading', 'uploading', 'done'])

    unsubItem()
    unsubPage()
  })

  it('rejects files over the server limit before opening XHR', () => {
    const { factory, sent } = createFakeXhrFactory()
    session.maxUploadBytes = 10
    const big = new File([new Uint8Array(11)], 'huge.bin')
    const [u] = enqueueFiles('eng', 7, [big], { xhrFactory: factory })

    expect(u.state).toBe('too_large')
    expect(sent).toHaveLength(0)
    expect(uploadsFor('eng', 7)).toHaveLength(1)
    expect(uploadsFor('eng', 7)[0].state).toBe('too_large')

    dismissUpload(u.id)
    expect(uploadsFor('eng', 7)).toHaveLength(0)
  })

  it('cancels an active upload and aborts XHR', () => {
    const { factory, sent } = createFakeXhrFactory()
    const file = new File(['abc'], 'a.txt')
    const [u] = enqueueFiles('eng', 7, [file], { xhrFactory: factory })
    const seen = []
    subscribeUpload(u.id, (snap) => seen.push(snap.state))

    cancelUpload(u.id)

    expect(sent[0].aborted).toBe(true)
    expect(uploadsFor('eng', 7)).toHaveLength(0)
    expect(getUpload(u.id)).toBeNull()
    expect(seen).toEqual(['uploading', 'cancelled'])
  })

  it('marks failed on network or HTTP error and retries with a new XHR', () => {
    const { factory, sent } = createFakeXhrFactory()
    const file = new File(['abc'], 'plan.pdf')
    const [u] = enqueueFiles('eng', 7, [file], { xhrFactory: factory })

    sent[0].onerror()
    expect(getUpload(u.id).state).toBe('failed')
    expect(uploadsFor('eng', 7)).toHaveLength(1)

    retryUpload(u.id)
    expect(sent).toHaveLength(2)
    expect(getUpload(u.id).state).toBe('uploading')

    const attachment = { id: 12, filename: 'plan.pdf', mime: 'application/pdf', size: 3, url: '/files/x/plan.pdf' }
    sent[1].status = 201
    sent[1].responseText = JSON.stringify(attachment)
    sent[1].onload()

    expect(getUpload(u.id).state).toBe('done')
    expect(uploadsFor('eng', 7)).toHaveLength(0)
  })
})
