<script>
  import { onMount, onDestroy } from 'svelte'
  import { Editor } from '@tiptap/core'
  import EditorToolbar from './EditorToolbar.svelte'
  import { extensions } from './extensions.js'

  // The rich editor (SPEC section 3: Tiptap). Loaded with import() only by the edit screen, so
  // Tiptap never reaches the first load (FRONTEND rule 11). `labels` is the `toolbar` strings.
  let { markdown = '', labels, mermaidLabels = undefined } = $props()

  let host = $state(null)
  let editor = $state.raw(null)
  let tick = $state(0) // bumped on every transaction so the pressed states follow the cursor

  export function getMarkdown() {
    return editor.getMarkdown()
  }

  export function focus() {
    editor?.commands.focus()
  }

  onMount(() => {
    editor = new Editor({
      element: host,
      extensions: extensions({ mermaidLabels }),
      content: markdown,
      contentType: 'markdown',
      editorProps: {
        attributes: {
          // `content` is the page view's class, so both share content.css.
          class: 'content editor-surface',
          role: 'textbox',
          'aria-multiline': 'true',
          'aria-label': labels.editor,
        },
      },
    })
    editor.on('transaction', () => tick++)
  })
  onDestroy(() => editor?.destroy())

  // shortcut: window.prompt for the link address; replace with a Popover form when links get a UI pass.
  function toggleLink() {
    const url = window.prompt(labels.linkPrompt, editor.getAttributes('link').href ?? '')
    if (url === null) return
    const chain = editor.chain().focus().extendMarkRange('link')
    if (url.trim()) chain.setLink({ href: url.trim() }).run()
    else chain.unsetLink().run()
  }

  let items = $derived.by(() => {
    tick
    const e = editor
    if (!e) return []
    const run = (fn) => () => fn(e.chain().focus()).run()
    return [
      ...[1, 2, 3].map((level) => ({
        id: `h${level}`,
        label: labels[`heading${level}`],
        text: `H${level}`,
        pressed: e.isActive('heading', { level }),
        gap: level === 1 ? false : undefined,
        onclick: run((c) => c.toggleHeading({ level })),
      })),
      { id: 'bold', label: labels.bold, icon: 'bold', gap: true, pressed: e.isActive('bold'), onclick: run((c) => c.toggleBold()) },
      { id: 'italic', label: labels.italic, icon: 'italic', pressed: e.isActive('italic'), onclick: run((c) => c.toggleItalic()) },
      { id: 'strike', label: labels.strike, icon: 'strike', pressed: e.isActive('strike'), onclick: run((c) => c.toggleStrike()) },
      { id: 'code', label: labels.code, icon: 'code', pressed: e.isActive('code'), onclick: run((c) => c.toggleCode()) },
      { id: 'link', label: labels.link, icon: 'link', pressed: e.isActive('link'), onclick: toggleLink },
      { id: 'bullet', label: labels.bulletList, icon: 'list-bullet', gap: true, pressed: e.isActive('bulletList'), onclick: run((c) => c.toggleBulletList()) },
      { id: 'ordered', label: labels.orderedList, icon: 'list-ordered', pressed: e.isActive('orderedList'), onclick: run((c) => c.toggleOrderedList()) },
      { id: 'task', label: labels.taskList, icon: 'list-task', pressed: e.isActive('taskList'), onclick: run((c) => c.toggleTaskList()) },
      {
        id: 'table',
        label: labels.table,
        icon: 'table',
        gap: true,
        pressed: e.isActive('table'),
        onclick: run((c) => c.insertTable({ rows: 3, cols: 3, withHeaderRow: true })),
      },
      { id: 'codeblock', label: labels.codeBlock, icon: 'code-block', pressed: e.isActive('codeBlock'), onclick: run((c) => c.toggleCodeBlock()) },
    ]
  })
</script>

<div class="editor">
  <EditorToolbar label={labels.label} {items} />
  <div class="frame" bind:this={host}></div>
</div>

<style>
  .editor {
    display: flex;
    flex-direction: column;
  }

  .frame {
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
  }

  .frame:focus-within {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .frame :global(.editor-surface) {
    min-height: calc(var(--content-max) / 2);
    padding: var(--s-4);
    outline: none;
    white-space: pre-wrap;
  }

  /* Tiptap's task list markup differs from the rendered page: label + checkbox, then the text. */
  .frame :global(ul[data-type='taskList']) {
    list-style: none;
    padding-left: 0;
  }

  .frame :global(ul[data-type='taskList'] li) {
    display: flex;
    gap: var(--s-2);
    align-items: flex-start;
  }

  .frame :global(ul[data-type='taskList'] li > div) {
    flex: 1;
    min-width: 0;
  }

  .frame :global(.selectedCell) {
    background: var(--sel-bg);
  }

  /* Obsidian syntax kept as written (obsidian.js): shown as code-like text, never edited inside. */
  .frame :global(.raw) {
    font-family: var(--font-mono);
    font-size: var(--t-code);
    line-height: var(--t-code-lh);
    background: var(--sunken);
    border-radius: var(--r-1);
    padding: calc(var(--s-1) / 2) var(--s-1);
    white-space: pre-wrap;
  }

  .frame :global(pre.raw) {
    display: block;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    padding: var(--s-3) var(--s-4);
    margin: var(--s-4) 0;
    overflow-x: auto;
  }

  .frame :global(.raw-wikilink) {
    color: var(--action);
  }

  .frame :global(.raw-comment) {
    color: var(--ink-muted);
  }

  .frame :global(.ProseMirror-selectednode) {
    outline: 2px solid var(--action);
  }

  .frame :global(.tableWrapper) {
    overflow-x: auto;
  }

  .frame :global(.mermaid-node) {
    margin: var(--s-4) 0;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
    overflow: hidden;
  }

  .frame :global(.mermaid-node-bar) {
    display: flex;
    align-items: center;
    padding: var(--s-1) var(--s-3);
    border-bottom: 1px solid var(--line);
    background: var(--chrome);
  }

  .frame :global(.mermaid-node-label) {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .frame :global(.mermaid-node pre.mermaid-source) {
    margin: 0;
    border: 0;
    border-radius: 0;
    border-bottom: 1px solid var(--line);
  }
</style>
