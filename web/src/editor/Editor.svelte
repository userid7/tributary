<script>
  import { onMount, onDestroy, untrack } from 'svelte'
  import { Editor } from '@tiptap/core'
  import EditorToolbar from './EditorToolbar.svelte'
  import EditorAttachments from './EditorAttachments.svelte'
  import AgentMarker from '../parts/AgentMarker.svelte'
  import FileDrop from '../ui/FileDrop.svelte'
  import MentionPicker from '../parts/MentionPicker.svelte'
  import MentionWarning from '../parts/MentionWarning.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { extensions } from './extensions.js'
  import { keepSource } from './sourceKeep.js'
  import { inlineForAttachment, contentForAttachment } from './uploadNodeView.js'
  import { enqueueFiles, onUploaded } from '../app/uploads.svelte.js'
  import { session } from '../app/session.svelte.js'
  import { bytesToMaxMb, isImageAttachment, uploaderName } from '../app/attachments.js'
  import { attachments as t } from '../app/strings/attachments.js'

  // The rich editor (SPEC section 3: Tiptap). Loaded with import() only by the edit screen, so
  // Tiptap never reaches the first load (FRONTEND rule 11). `labels` is the `toolbar` strings.
  // `attach` = { spaceKey, pageId, title, files } for a saved page; without it there is no page to
  // attach files to (Attach file is off and the hint says so).
  // `mentions` = { search(query) -> { ok, people }, spaceName } turns on the @ picker; people who
  // cannot see the space are listed under the editor until their @name is gone.
  // `spaceKey` turns on the [[ page picker (titles of that space's pages); it loads on the first `[[`.
  // `ticket` swaps the word page for ticket in the attachment hints.
  // `onchange()` is called when the text changes (not for the cursor), so a screen can keep a draft.
  let { markdown = '', labels, mermaidLabels = undefined, attach = undefined, mentions = undefined, spaceKey = undefined, ticket = false, onchange = undefined } = $props()

  const uid = $props.id()
  const pickerId = `mention-${uid}`
  const linkId = `pagelink-${uid}`
  let host = $state(null)
  let pickerHost = $state(null)
  let token = $state.raw(null) // the @word before the cursor: { from, to, query }
  let found = $state([])
  let pickerStatus = $state('ready')
  let shown = $state(false)
  let active = $state(0)
  let dismissed = $state(-1) // Escape closes the picker for the @ it was on
  let blind = $state([]) // picked people who cannot see the space
  let seq = 0
  let slow
  let fileInput = $state(null)
  let hadSelection = false // false until the cursor was placed: Insert in page then goes to the end
  let added = $state([]) // files uploaded while editing, newest first, before the page is reloaded
  let maxMb = $derived(bytesToMaxMb(session.maxUploadBytes))
  let files = $derived([...added.filter((a) => !(attach?.files ?? []).some((f) => f.id === a.id)), ...(attach?.files ?? [])])
  let editor = $state.raw(null)
  let linkToken = $state.raw(null) // the [[word before the cursor: { from, to, query }
  let LinkPicker = $state(null) // PageLinkPicker.svelte, imported on the first [[
  let linkPicker = $state(null)
  let open = $derived(Boolean(mentions && token && shown && token.from !== dismissed))
  let tick = $state(0) // bumped on every transaction so the pressed states follow the cursor

  // A focused editor that a Svelte block removes (a save, the conflict screen) fires blur while the block runs;
  // Tiptap answers with a transaction, and writing state there throws state_unsafe_mutation. untrack allows it.
  const quiet = (fn) => (...args) => untrack(() => fn(...args))

  async function searchPeople(query) {
    const mine = ++seq
    clearTimeout(slow)
    slow = setTimeout(() => {
      if (mine === seq) {
        pickerStatus = 'loading'
        shown = true
      }
    }, 300)
    const res = await mentions.search(query)
    if (mine !== seq) return
    clearTimeout(slow)
    found = res.ok ? res.people : []
    pickerStatus = res.ok ? 'ready' : 'error'
    active = 0
    shown = true
  }

  // Called on every transaction with the @word before the cursor (or null).
  function mentionChanged(next, view) {
    if (!mentions) return
    if (!next) {
      token = null
      shown = false
      seq++
      clearTimeout(slow)
      return
    }
    const same = token && token.from === next.from && token.query === next.query
    token = next
    if (same) return
    place(view, next.to)
    searchPeople(next.query)
  }

  // The picker sits under the cursor; the position goes in as CSS variables, not inline styles.
  function place(view, pos) {
    try {
      const caret = view.coordsAtPos(pos)
      const box = pickerHost.parentElement.getBoundingClientRect()
      pickerHost.style.setProperty('--caret-x', `${caret.left - box.left}px`)
      pickerHost.style.setProperty('--caret-y', `${caret.bottom - box.top}px`)
    } catch {
      // no layout (tests): the picker stays at the corner
    }
  }

  // Called on every transaction with the [[word before the cursor (or null).
  function linkChanged(next, view) {
    if (!next) {
      linkToken = null
      return
    }
    if (!LinkPicker) import('./PageLinkPicker.svelte').then((m) => (LinkPicker = m.default))
    const same = linkToken && linkToken.from === next.from && linkToken.to === next.to && linkToken.query === next.query
    if (same) return
    linkToken = next
    place(view, next.to)
  }

  const linkKey = (event) => linkPicker?.handleKey(event) ?? false

  function mentionKey(event) {
    if (!open) return false
    const rows = found.length
    if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && rows) {
      active = (active + (event.key === 'ArrowDown' ? 1 : -1) + rows) % rows
      return true
    }
    if ((event.key === 'Enter' || event.key === 'Tab') && rows) {
      choose(found[active])
      return true
    }
    if (event.key === 'Escape') {
      dismissed = token.from
      return true
    }
    return false
  }

  function choose(person) {
    const at = token
    token = null
    shown = false
    seq++
    editor.chain().focus().insertContentAt({ from: at.from, to: at.to }, { type: 'text', text: `@${person.username} ` }).run()
    if (!person.can_see && !blind.some((b) => b.username === person.username)) {
      blind = [...blind, { username: person.username, display_name: person.display_name }]
    }
  }

  // The people the save would not reach: picked, and their @name still in the text.
  let blindNow = $derived.by(() => {
    tick
    const text = editor ? editor.getText().toLowerCase() : ''
    return blind.filter((b) => text.includes(`@${b.username.toLowerCase()}`))
  })

  $effect(() => {
    if (!editor) return
    if (open && found.length) editor.view.dom.setAttribute('aria-activedescendant', `${pickerId}-${active}`)
    else editor.view.dom.removeAttribute('aria-activedescendant')
  })

  // The text the page loaded with, so blocks that were not edited are saved as they were (sourceKeep.js).
  let kept

  export function getMarkdown() {
    return kept.getMarkdown()
  }

  /** The file name of an upload still in the text, or ''. */
  export function pendingUpload() {
    let name = ''
    editor.state.doc.descendants((n) => {
      if (!name && n.type.name === 'uploadPlaceholder') name = n.attrs.name
    })
    return name
  }

  export function focus() {
    editor?.commands.focus()
  }

  onMount(() => {
    editor = new Editor({
      element: host,
      extensions: extensions({
        mermaidLabels,
        maxMb: bytesToMaxMb(session.maxUploadBytes),
        mention: mentions ? { onchange: quiet(mentionChanged), onkeydown: mentionKey } : undefined,
        pageLink: spaceKey ? { onchange: quiet(linkChanged), onkeydown: linkKey } : undefined,
      }),
      content: markdown,
      contentType: 'markdown',
      editorProps: {
        // The caret stays clear of the sticky save bar (DESIGN 7.1 P10).
        scrollThreshold: { top: 0, right: 0, bottom: 80, left: 0 },
        scrollMargin: { top: 0, right: 0, bottom: 80, left: 0 },
        attributes: {
          // `content` is the page view's class, so both share content.css.
          class: 'content editor-surface',
          role: 'textbox',
          'aria-multiline': 'true',
          'aria-label': labels.editor,
        },
        // Pasted files go to the queue; the page's own text and images still paste as usual.
        handlePaste: (_view, event) => {
          const list = Array.from(event.clipboardData?.files ?? [])
          if (list.length === 0 || !attach) return false
          event.preventDefault()
          attachFiles(list)
          return true
        },
      },
    })
    kept = keepSource(editor, markdown)
    editor.on('transaction', quiet(() => tick++))
    editor.on('update', quiet(() => onchange?.()))
    editor.on('focus', () => (hadSelection = true))
    editor.on('selectionUpdate', () => (hadSelection = true))
  })
  onDestroy(() => {
    clearTimeout(slow)
    editor?.destroy()
  })

  $effect(() => {
    if (!attach) return
    return onUploaded(attach.spaceKey, attach.pageId, (att) => {
      if (!added.some((a) => a.id === att.id)) added = [att, ...added]
    })
  })

  // Where a file goes: the drop point, else the cursor, else the end of the text.
  function attachFiles(list, event) {
    if (!attach || !editor || list.length === 0) return
    const dropPos = event?.type === 'drop' ? editor.view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos : undefined
    const queued = enqueueFiles(attach.spaceKey, attach.pageId, list, { maxBytes: session.maxUploadBytes })
    const nodes = queued.map((u) => ({ type: 'uploadPlaceholder', attrs: { uploadId: u.id, name: u.name } }))
    const pos = dropPos ?? (hadSelection ? editor.state.selection.to : editor.state.doc.content.size)
    editor.chain().focus().insertContentAt(pos, nodes).run()
  }

  function pickFiles(event) {
    const list = Array.from(event.currentTarget.files ?? [])
    event.currentTarget.value = ''
    attachFiles(list)
  }

  export function insertInPage(file) {
    const chain = editor.chain().focus()
    if (hadSelection) chain.insertContentAt(editor.state.selection.to, inlineForAttachment(file))
    else chain.insertContentAt(editor.state.doc.content.size, contentForAttachment(file))
    chain.run()
    pushToast({ message: (isImageAttachment(file) ? t.insertedImageToast : t.insertedLinkToast)(file.filename) })
  }

  // shortcut: window.prompt for the link address; replace with a Popover form when links get a UI pass.
  function toggleLink() {
    const url = window.prompt(labels.linkPrompt, editor.getAttributes('link').href ?? '')
    if (url === null) return
    const chain = editor.chain().focus().extendMarkRange('link')
    if (url.trim()) chain.setLink({ href: url.trim() }).run()
    else chain.unsetLink().run()
  }

  // A starter Mermaid block after the current block, or in place of an empty line; the caret ends inside it.
  function insertDiagram() {
    const end = editor.state.selection.$to
    const blank = end.parent.isTextblock && end.parent.content.size === 0
    const from = blank ? end.before() : end.after()
    const sample = labels.diagramStarter
    const node = { type: 'codeBlock', attrs: { language: 'mermaid' }, content: [{ type: 'text', text: sample }] }
    editor
      .chain()
      .focus()
      .insertContentAt(blank ? { from, to: end.after() } : from, node)
      .setTextSelection(from + 1 + sample.length)
      .run()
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
      { id: 'callout', label: labels.callout, icon: 'callout', gap: true, pressed: e.isActive('callout'), onclick: run((c) => c.wrapIn('callout')) },
      { id: 'diagram', label: labels.diagram, icon: 'diagram', pressed: e.isActive('codeBlock', { language: 'mermaid' }), onclick: insertDiagram },
      { id: 'attach', label: labels.attachFile, icon: 'paperclip', gap: true, disabled: !attach, onclick: () => fileInput.click() },
    ]
  })
</script>

{#snippet marker(file)}
  <AgentMarker compact keyName={file.via} owner={uploaderName(file)} isMe={!!file.uploaded_by?.username && file.uploaded_by.username === session.user?.username} />
{/snippet}

<div class="editor">
  <div class="mention-host" bind:this={pickerHost}>
    {#if open}
      <MentionPicker
        id={pickerId}
        query={token.query}
        people={found}
        status={pickerStatus}
        {active}
        spaceName={mentions.spaceName}
        onpick={choose}
      />
    {/if}
    {#if linkToken && LinkPicker}
      <LinkPicker bind:this={linkPicker} id={linkId} {editor} {spaceKey} token={linkToken} />
    {/if}
  </div>
  <EditorToolbar label={labels.label} {items} />
  <input bind:this={fileInput} type="file" multiple hidden onchange={pickFiles} />
  <FileDrop
    variant="overlay"
    label={t.dropTitle(attach?.title ?? '')}
    hint={t.editorDropHint(maxMb)}
    disabled={!attach}
    onfiles={attachFiles}
  >
    <div class="frame" bind:this={host}></div>
  </FileDrop>
  {#if blindNow.length > 0}
    <MentionWarning people={blindNow} spaceName={mentions?.spaceName ?? ''} context="save" />
  {/if}
  {#if attach}
    <EditorAttachments {files} {ticket} oninsert={insertInPage} agentMarker={marker} />
  {:else}
    <p class="unsaved">{ticket ? t.unsavedTicketHint : t.unsavedPageHint}</p>
  {/if}
</div>

<style>
  .editor {
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .mention-host {
    position: absolute;
    z-index: 3;
    left: min(var(--caret-x, 0px), calc(100% - var(--suggest-w)));
    top: var(--caret-y, 0px);
    width: min(var(--suggest-w), 100%);
    height: 0;
  }

  .unsaved {
    margin: var(--s-3) 0 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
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
    padding: var(--s-0) var(--s-1);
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

  /* A callout's title is a text field in the title row (obsidian.js). */
  .frame :global(.callout-title-input) {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    letter-spacing: inherit;
  }

  .frame :global(.callout-title-input::placeholder) {
    color: var(--ink-muted);
  }

  .frame :global(.callout-title-input:focus-visible) {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (pointer: coarse) {
    .frame :global(.callout-title-input) {
      min-height: var(--touch-target);
    }

    /* The label wraps the checkbox, so a 44 px label is the tap area; negative margins keep the line as a 24 px box. */
    .frame :global(ul[data-type='taskList'] li > label) {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      min-width: var(--touch-target);
      min-height: var(--touch-target);
      margin: calc((var(--target-min) - var(--touch-target)) / 2);
    }

    .frame :global(ul[data-type='taskList'] li > label input) {
      width: var(--target-min);
      height: var(--target-min);
    }
  }

  .frame :global(.ProseMirror-selectednode) {
    outline: 2px solid var(--action);
  }

  .frame :global(.tableWrapper) {
    overflow-x: auto;
  }

  .frame :global(img) {
    max-width: 100%;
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
