// ProseMirror node view for fenced ```mermaid code blocks: keeps the editable code block
// on top and mounts a live debounced preview below it. Mermaid itself is imported only when a
// mermaid block exists in a mounted editor.
import { Extension } from '@tiptap/core'
import { Plugin, PluginKey } from '@tiptap/pm/state'
import { mount, unmount } from 'svelte'
import { mermaidEditor } from '../app/strings/editor.js'
import { createPreviewProps } from './mermaidState.svelte.js'

function createPlainCodeView(initialNode) {
  const pre = document.createElement('pre')
  const code = document.createElement('code')
  if (initialNode.attrs.language) {
    code.className = `language-${initialNode.attrs.language}`
  }
  pre.appendChild(code)

  return {
    dom: pre,
    contentDOM: code,
    update(updatedNode) {
      if (updatedNode.type !== initialNode.type) return false
      if (updatedNode.attrs.language === 'mermaid') return false
      code.className = updatedNode.attrs.language ? `language-${updatedNode.attrs.language}` : ''
      return true
    },
  }
}

function createMermaidCodeView(initialNode, editor, view, labels) {
  const root = document.createElement('div')
  root.className = 'mermaid-node'
  root.setAttribute('data-language', 'mermaid')

  const bar = document.createElement('div')
  bar.className = 'mermaid-node-bar'
  bar.contentEditable = 'false'

  const labelEl = document.createElement('span')
  labelEl.className = 'mermaid-node-label'
  labelEl.textContent = labels.diagram
  bar.appendChild(labelEl)

  const pre = document.createElement('pre')
  pre.className = 'mermaid-source'
  const code = document.createElement('code')
  code.className = 'language-mermaid'
  pre.appendChild(code)

  const previewHost = document.createElement('div')
  previewHost.className = 'mermaid-preview-host'
  previewHost.contentEditable = 'false'

  root.append(bar, pre, previewHost)

  let destroyed = false
  let mountedPreview = null
  const previewProps = createPreviewProps(initialNode.textContent, labels)

  // Headless editors (such as roundtrip.test.js) have no mounted element and must not load mermaid.
  if (editor.options.element || view.dom?.isConnected) {
    import('./MermaidPreview.svelte').then(({ default: MermaidPreview }) => {
      if (destroyed) return
      mountedPreview = mount(MermaidPreview, {
        target: previewHost,
        props: previewProps,
      })
    })
  }

  return {
    dom: root,
    contentDOM: code,
    update(updatedNode) {
      if (updatedNode.type !== initialNode.type) return false
      if (updatedNode.attrs.language !== 'mermaid') return false
      if (updatedNode.textContent !== previewProps.source) {
        previewProps.source = updatedNode.textContent
      }
      return true
    },
    stopEvent(event) {
      return previewHost.contains(event.target)
    },
    ignoreMutation(mutation) {
      return !code.contains(mutation.target)
    },
    destroy() {
      destroyed = true
      if (mountedPreview) {
        unmount(mountedPreview)
        mountedPreview = null
      }
    },
  }
}

export const MermaidPreviewExtension = Extension.create({
  name: 'mermaidPreview',
  addOptions() {
    return {
      labels: null,
    }
  },
  addProseMirrorPlugins() {
    const editor = this.editor
    const labels = { ...mermaidEditor, ...(this.options.labels ?? {}) }
    return [
      new Plugin({
        key: new PluginKey('mermaidPreview'),
        props: {
          nodeViews: {
            codeBlock(node, view) {
              if (node.attrs.language === 'mermaid') {
                return createMermaidCodeView(node, editor, view, labels)
              }
              return createPlainCodeView(node)
            },
          },
        },
      }),
    ]
  },
})
