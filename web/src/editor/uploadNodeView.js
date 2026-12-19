// The upload placeholder: a block atom with a node view that follows one upload in the shared
// queue (app/uploads.svelte.js). Uploading, failed and too large draw UploadPlaceholder; when the
// upload is done the block is replaced by the image or by a link with the file name. The node
// writes nothing to Markdown, so an unfinished upload never reaches a saved page.
import { Node } from '@tiptap/core'
import { mount, unmount } from 'svelte'
import UploadPlaceholder from './UploadPlaceholder.svelte'
import { createUploadProps } from './uploadState.svelte.js'
import { subscribeUpload, cancelUpload, retryUpload, dismissUpload } from '../app/uploads.svelte.js'
import { isImageAttachment } from '../app/attachments.js'

// The inline piece for an attached file: the image for pictures, else a link with the file name.
export function inlineForAttachment(att) {
  if (isImageAttachment(att)) return { type: 'image', attrs: { src: att.url, alt: att.filename } }
  return { type: 'text', text: att.filename, marks: [{ type: 'link', attrs: { href: att.url } }] }
}

// What replaces the placeholder once the file is attached.
export const contentForAttachment = (att) => ({ type: 'paragraph', content: [inlineForAttachment(att)] })

export const UploadPlaceholderNode = Node.create({
  name: 'uploadPlaceholder',
  group: 'block',
  atom: true,
  selectable: true,
  draggable: false,
  addOptions: () => ({ maxMb: 25 }),
  addAttributes: () => ({ uploadId: { default: null }, name: { default: '' } }),
  parseHTML: () => [{ tag: 'div[data-upload-placeholder]' }],
  renderHTML: ({ node }) => ['div', { 'data-upload-placeholder': node.attrs.uploadId ?? '' }],
  renderMarkdown: () => '',
  addNodeView() {
    const options = this.options
    return ({ node, editor, getPos }) => {
      const uploadId = node.attrs.uploadId
      const dom = document.createElement('div')
      dom.className = 'upload-node'
      dom.contentEditable = 'false'
      dom.setAttribute('data-upload-placeholder', uploadId ?? '')

      const range = () => {
        const pos = getPos()
        return typeof pos === 'number' ? { from: pos, to: pos + node.nodeSize } : null
      }
      const removeSelf = () => {
        const r = range()
        if (r) editor.chain().deleteRange(r).run()
      }

      const props = createUploadProps({
        name: node.attrs.name,
        loaded: 0,
        total: 0,
        state: 'uploading',
        maxMb: options.maxMb,
        oncancel: () => cancelUpload(uploadId),
        onretry: () => retryUpload(uploadId),
        onremove: () => {
          dismissUpload(uploadId)
          removeSelf()
        },
      })
      const mounted = mount(UploadPlaceholder, { target: dom, props })

      let finished = false
      const unsubscribe = subscribeUpload(uploadId, (snap) => {
        if (finished) return
        if (snap.state === 'cancelled') {
          finished = true
          queueMicrotask(removeSelf)
          return
        }
        props.name = snap.name
        props.loaded = snap.loaded
        props.total = snap.total
        props.state = snap.state
        if (snap.state === 'done' && snap.attachment) {
          finished = true
          // Not inside the subscription: the queue may call it while the view is still being built.
          queueMicrotask(() => {
            const r = range()
            if (r) editor.chain().insertContentAt(r, contentForAttachment(snap.attachment)).run()
          })
        }
      })

      return {
        dom,
        stopEvent: () => true,
        ignoreMutation: () => true,
        update: (updated) => updated.type === node.type && updated.attrs.uploadId === uploadId,
        destroy() {
          unsubscribe()
          unmount(mounted)
        },
      }
    }
  },
})
