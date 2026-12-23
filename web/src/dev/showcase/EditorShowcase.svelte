<script>
  import { onMount } from 'svelte'
  import EditorToolbar from '../../editor/EditorToolbar.svelte'
  import FormAlert from '../../ui/FormAlert.svelte'
  import Button from '../../ui/Button.svelte'
  import Loading from '../../ui/Loading.svelte'
  import { toolbar as t, edit as e } from '../../app/strings/editor.js'

  const none = () => {}
  const base = [
    { id: 'h1', label: t.heading1, text: 'H1' },
    { id: 'h2', label: t.heading2, text: 'H2' },
    { id: 'h3', label: t.heading3, text: 'H3' },
    { id: 'bold', label: t.bold, icon: 'bold', gap: true },
    { id: 'italic', label: t.italic, icon: 'italic' },
    { id: 'strike', label: t.strike, icon: 'strike' },
    { id: 'code', label: t.code, icon: 'code' },
    { id: 'link', label: t.link, icon: 'link' },
    { id: 'bullet', label: t.bulletList, icon: 'list-bullet', gap: true },
    { id: 'ordered', label: t.orderedList, icon: 'list-ordered' },
    { id: 'task', label: t.taskList, icon: 'list-task' },
    { id: 'table', label: t.table, icon: 'table', gap: true },
    { id: 'codeblock', label: t.codeBlock, icon: 'code-block' },
    { id: 'callout', label: t.callout, icon: 'callout', gap: true },
    { id: 'diagram', label: t.diagram, icon: 'diagram' },
  ].map((i) => ({ ...i, onclick: none }))
  const pressed = base.map((i) => ({ ...i, pressed: ['h2', 'bold', 'bullet', 'callout'].includes(i.id) }))
  const disabled = base.map((i) => ({ ...i, disabled: ['link', 'table', 'diagram'].includes(i.id) }))

  // The real editor, loaded the way the edit screen loads it: its own chunk, on demand.
  let Editor = $state(null)
  onMount(() => import('../../editor/Editor.svelte').then((m) => (Editor = m.default)))
  const sample = '## Release notes\n\nWrite **bold**, *italic* or `code`. Try `# `, `- `, `1. `, `[ ] ` and ``` at the start of a line.\n\n| Target | Size |\n| --- | --- |\n| linux | 12 MB |\n\n- [x] Shipped\n- [ ] Announced\n\n> [!warning] Edit this title\n> The title is a text field; Enter in it jumps to the body.\n\n> [!tip] Title only\n'
</script>

<section class="panel">
  <h2>Editor</h2>
  <p class="note">The formatting toolbar and the Tiptap editor (DESIGN 5.6). The editor shares content.css with the page view.</p>

  <div class="group">
    <h3>Toolbar, default</h3>
    <EditorToolbar label={t.label} items={base} />
  </div>

  <div class="group">
    <h3>Toolbar, pressed (cursor inside a level 2 heading, bold text, in a bulleted list)</h3>
    <EditorToolbar label={t.label} items={pressed} />
  </div>

  <div class="group">
    <h3>Toolbar, some buttons disabled</h3>
    <EditorToolbar label={t.label} items={disabled} />
  </div>

  <div class="group">
    <h3>Editor with sample content</h3>
    {#if Editor}
      <Editor markdown={sample} labels={t} />
    {:else}
      <Loading variant="rows" label={e.loadingEditor} />
    {/if}
  </div>

  <div class="group">
    <h3>Save bar: ready, saving</h3>
    <div class="row">
      <Button variant="primary">{e.save}</Button>
      <Button variant="primary" loading>{e.saving}</Button>
      <Button>{e.cancel}</Button>
    </div>
  </div>

  <div class="group">
    <h3>Save failed (the text stays in the editor)</h3>
    <FormAlert title={e.failTitle} message={e.fail} />
  </div>

  <div class="group">
    <h3>Save refused: someone saved first</h3>
    <FormAlert title={e.staleTitle} message={e.stale} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .note {
    margin: 0 0 var(--s-4);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-bottom: var(--s-5);
  }

  .row {
    display: flex;
    gap: var(--s-3);
  }

  h2,
  h3 {
    margin: 0;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
