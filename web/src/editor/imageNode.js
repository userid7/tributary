// Inline image node for attached pictures: `![alt](/files/<sha256>/<name>)` in Markdown, a plain
// <img> in the editor. StarterKit has no image node and no package is added for it.
import { Node } from '@tiptap/core'

const escapeAlt = (s) => String(s ?? '').replace(/[[\]\\]/g, '\\$&')

export const ImageNode = Node.create({
  name: 'image',
  group: 'inline',
  inline: true,
  atom: true,
  draggable: true,
  addAttributes: () => ({
    src: { default: '' },
    alt: { default: '' },
    title: { default: null },
  }),
  parseHTML: () => [
    {
      tag: 'img[src]',
      getAttrs: (el) => ({
        src: el.getAttribute('src'),
        alt: el.getAttribute('alt') ?? '',
        title: el.getAttribute('title'),
      }),
    },
  ],
  renderHTML: ({ node }) => [
    'img',
    { src: node.attrs.src, alt: node.attrs.alt, ...(node.attrs.title ? { title: node.attrs.title } : {}) },
  ],
  parseMarkdown: (token) => ({
    type: 'image',
    attrs: { src: token.href, alt: token.text ?? '', title: token.title ?? null },
  }),
  renderMarkdown: (node) => {
    const { src, alt, title } = node.attrs
    return `![${escapeAlt(alt)}](${src}${title ? ` "${String(title).replace(/"/g, '\\"')}"` : ''})`
  },
})
