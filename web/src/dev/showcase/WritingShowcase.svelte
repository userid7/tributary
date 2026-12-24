<script>
  import StartFrom from '../../parts/StartFrom.svelte'
  import PageActions from '../../parts/PageActions.svelte'
  import Tree from '../../ui/Tree.svelte'
  import CommentSection from '../../parts/CommentSection.svelte'
  import CommentComposer from '../../parts/CommentComposer.svelte'
  import InlineQuote from '../../parts/InlineQuote.svelte'

  // Sample content, not real pages. Writing extras (DESIGN 5.24a): Start from, the page More menu, the tree label.
  const templates = [
    { name: 'Weekly sync', builtin: false, id: 7, markdown: '## Weekly sync' },
    { name: 'Meeting notes', builtin: true, id: null, markdown: '## Meeting notes' },
    { name: 'Decision record', builtin: true, id: null, markdown: '## Decision record' },
  ]
  const ready = async () => ({ ok: true, data: { templates } })
  const builtInsOnly = async () => ({ ok: true, data: { templates: templates.slice(1) } })
  const failed = async () => ({ ok: false, status: 500 })
  const loading = () => new Promise(() => {})
  let picked = $state('(nothing picked yet)')
  const pick = (md) => (picked = md || '(blank)')

  const page = { id: 1, title: 'Runbook', slug: 'runbook', version: 3, updated_at: 1798156800, watching: false, watchers: { count: 0 } }
  const noop = () => {}
  const items = [
    { id: 1, label: 'Runbooks', href: '#', children: [] },
    { id: 2, label: 'Weekly sync', tag: 'Template', href: '#', children: [] },
  ]

  // Comments on selected text: an open one, one whose text is gone, a resolved one, and a reply.
  const alice = { id: 1, username: 'alice', display_name: 'Alice Wong' }
  const at = Math.floor(Date.now() / 1000) - 7200
  const note = (id, quote, over = {}) => ({
    id,
    parent_id: null,
    author: alice,
    via: null,
    html: '<p>Is this still true after the move?</p>',
    markdown: 'Is this still true after the move?',
    created_at: at,
    edited_at: null,
    deleted: false,
    replies: [],
    anchor: { quote, prefix: '', suffix: '' },
    resolved_at: null,
    ...over,
  })
  const inlineThreads = [
    note(1, 'Restart the worker before the migration', {
      replies: [{ ...note(2, '', { parent_id: 1, html: '<p>Yes, the order matters.</p>' }), anchor: null }],
    }),
    note(3, 'Wait for the queue to drain'),
    note(4, 'Check the dashboard', { resolved_at: at + 60 }),
  ]
  const answer = () => Promise.resolve({ ok: true })
  let quote = $state('Restart the worker before the migration')
  let text = $state('')
</script>

<section class="panel">
  <h2>Start from (New page)</h2>
  <p class="note">Blank first, then this space's templates, then the built-ins. Picking fills the editor (here: the line under each box).</p>
  <div class="group">
    <h3>Ready</h3>
    <StartFrom spaceKey="eng" fetcher={ready} onpick={pick} />
  </div>
  <div class="group">
    <h3>Space with no templates of its own (built-ins only)</h3>
    <StartFrom spaceKey="eng" fetcher={builtInsOnly} onpick={pick} />
  </div>
  <div class="group">
    <h3>Typed text in the editor: picking asks first</h3>
    <StartFrom spaceKey="eng" fetcher={ready} typed={() => true} onpick={pick} />
  </div>
  <div class="group">
    <h3>Loading</h3>
    <StartFrom spaceKey="eng" fetcher={loading} onpick={pick} />
  </div>
  <div class="group">
    <h3>Could not load</h3>
    <StartFrom spaceKey="eng" fetcher={failed} onpick={pick} />
  </div>
  <p class="note" role="status">Picked: {picked}</p>
</section>

<section class="panel">
  <h2>Page actions with the More menu</h2>
  <p class="note">More holds Use as a template (editors), Download Markdown and Print or save as PDF.</p>
  <div class="group">
    <h3>Editor, normal page</h3>
    <div class="row"><PageActions {page} spaceKey="eng" canEdit={true} watchLabel="Watch" attachLabel="Attach file" onwatch={noop} onattach={noop} onfiles={noop} pagePath="/s/eng/p/1-runbook" onmove={noop} ondelete={noop} /></div>
  </div>
  <div class="group">
    <h3>Editor, template page (the item reads Stop using as a template)</h3>
    <div class="row"><PageActions page={{ ...page, template: true }} spaceKey="eng" canEdit={true} watchLabel="Watch" attachLabel="Attach file" onwatch={noop} onattach={noop} onfiles={noop} pagePath="/s/eng/p/1-runbook" onmove={noop} ondelete={noop} /></div>
  </div>
  <div class="group">
    <h3>Viewer (no template item)</h3>
    <div class="row"><PageActions {page} spaceKey="eng" canEdit={false} watchLabel="Watch" attachLabel="Attach file" onwatch={noop} onattach={noop} onfiles={noop} pagePath="/s/eng/p/1-runbook" /></div>
  </div>
</section>

<section class="panel">
  <h2>Template label in the page tree</h2>
  <div class="group">
    <Tree label="Pages" {items} />
  </div>
</section>

<section class="panel">
  <h2>Comments on selected text</h2>
  <p class="note">Open, text changed (the second one has no Show in page), and a resolved one under the fold. Resolve and Reopen answer ok here.</p>
  <div class="group">
    <CommentSection
      status="ready"
      threads={inlineThreads}
      me={alice}
      resolvable
      missing={new Set([3])}
      onshow={() => {}}
      onresolve={answer}
      onpost={answer}
    />
  </div>
  <h3>The comment box with a quote</h3>
  <div class="group">
    <CommentComposer label="Add a comment" bind:value={text} me={alice} {quote} onclearquote={() => (quote = undefined)} onpost={answer} />
  </div>
  <h3>The quote block alone</h3>
  <div class="group">
    <InlineQuote text="Restart the worker before the migration" caption="Commenting on" />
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
    flex-wrap: wrap;
    gap: var(--s-2);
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
