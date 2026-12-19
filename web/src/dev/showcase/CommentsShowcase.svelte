<script>
  import CommentItem from '../../parts/CommentItem.svelte'
  import CommentSection from '../../parts/CommentSection.svelte'
  import CommentComposer from '../../parts/CommentComposer.svelte'
  import SearchCommentHits from '../../parts/SearchCommentHits.svelte'
  import SearchResults from '../../parts/SearchResults.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'

  const me = { id: 1, username: 'alice', display_name: 'Alice Wong' }
  const bob = { id: 2, username: 'bob', display_name: 'Bob Santoso' }
  const at = Math.floor(Date.now() / 1000) - 7200

  const make = (id, over = {}) => ({
    id,
    parent_id: null,
    author: me,
    via: null,
    html: '<p>Rolled back at 14:05. The <code>migrate</code> step was the slow one.</p>',
    markdown: 'Rolled back at 14:05. The `migrate` step was the slow one.',
    created_at: at,
    edited_at: null,
    deleted: false,
    replies: [],
    ...over,
  })

  const ok = () => Promise.resolve({ ok: true })
  const never = () => new Promise(() => {})
  const fail = () => Promise.resolve({ ok: false })

  const threads = [
    make(1, {
      replies: [
        make(2, { parent_id: 1, author: bob, via: 'Claude Code', html: '<p>Agreed, <span class="mention mention-you" data-username="alice">@alice</span>. I will add it to the runbook.</p>' }),
        make(3, { parent_id: 1, author: bob, edited_at: at + 600, html: '<p>Added. See <a href="#">Deploy guide</a>.</p>' }),
      ],
    }),
    make(4, { author: null, via: null, html: null, markdown: null, deleted: true, replies: [make(5, { parent_id: 4, author: bob, html: '<p>The original question is gone, but the answer stands.</p>' })] }),
  ]

  const MB = 1024 * 1024
  const editorBox = { spaceKey: 'eng', pageId: 7, title: 'Deploy guide', maxBytes: 25 * MB }
  const snap = (id, name, state, loaded, total) => ({ id, name, state, loaded, total })
  const hits = [
    { comment_id: 31, page_id: 9, space_key: 'ops', page_title: 'Incident review', slug: 'incident-review', snippet: { text: 'We should deploy slower on Fridays', ranges: [{ start: 10, end: 16 }] } },
    { comment_id: 44, page_id: 12, space_key: 'eng', page_title: 'Deploy guide', slug: 'deploy-guide', snippet: { text: 'Deploy notes for the Friday freeze', ranges: [{ start: 0, end: 6 }] } },
  ]
  let top = $state('')
  let attached = $state('Rolled back at 14:05.')
  let uploading = $state([snap('u1', 'rollout-plan.pdf', 'uploading', 1.1 * MB, 2.4 * MB)])
  let tooLarge = $state([snap('u2', 'recording.mov', 'too_large', 180 * MB, 180 * MB)])
  let upFailed = $state([snap('u3', 'rollout-plan.pdf', 'failed', 0.5 * MB, 2.4 * MB)])
  let spaceAdmin = $state(false)
</script>

<section class="panel">
  <h2>Comments (DESIGN 5.24)</h2>
  <p class="note">
    The section under Attachments. Click the words under each comment: Edit, Delete, Reply. Each box below is wired to a different outcome so every state can be reached.
  </p>

  <h3>CommentItem: normal, agent, edited, highlighted, deleted</h3>
  <div class="stack">
    <CommentItem comment={make(1)} {me} onreply={() => {}} />
    <CommentItem comment={make(2, { author: bob, via: 'Claude Code' })} {me} />
    <CommentItem comment={make(3, { edited_at: at + 600 })} {me} />
    <CommentItem comment={make(4, { author: bob })} {me} highlighted />
    <CommentItem comment={make(5, { author: null, html: null, deleted: true })} {me} />
  </div>

  <h3>Editing: saves, saving (never answers), save failed</h3>
  <div class="stack">
    <CommentItem comment={make(6)} {me} onsave={ok} />
    <CommentItem comment={make(7)} {me} onsave={never} />
    <CommentItem comment={make(8)} {me} onsave={fail} />
  </div>

  <h3>Delete: confirm on your own, with replies, as a space admin on someone else's, delete failed</h3>
  <div class="stack">
    <CommentItem comment={make(9)} {me} ondelete={ok} />
    <CommentItem comment={make(10)} {me} hasReplies ondelete={ok} />
    <CommentItem comment={make(11, { author: bob })} {me} isSpaceAdmin ondelete={ok} />
    <CommentItem comment={make(12)} {me} ondelete={fail} />
  </div>

  <h3>The section: ready, with a space admin's Delete on every comment</h3>
  <label class="switch"><input type="checkbox" bind:checked={spaceAdmin} /> Signed in as a space admin</label>
  <CommentSection
    status="ready"
    {threads}
    {me}
    isSpaceAdmin={spaceAdmin}
    highlight={3}
    onpost={() => { pushToast({ message: 'Comment posted.' }); return ok() }}
    onsave={ok}
    ondelete={ok}
  />

  <h3>The section: empty, loading, error</h3>
  <div class="stack">
    <CommentSection status="ready" threads={[]} {me} onpost={ok} />
    <CommentSection status="loading" loadingDelay={0} />
    <CommentSection status="error" onretry={() => pushToast({ message: 'Loading again.' })} />
  </div>

  <h3>CommentComposer: idle, posting (never answers), post failed, with text</h3>
  <div class="stack">
    <CommentComposer label="Add a comment" bind:value={top} {me} onpost={ok} />
    <CommentComposer label="Add a comment" {me} value="Looks good to me." onpost={never} />
    <CommentComposer label="Reply to Bob Santoso" {me} value="Thanks, merging now." postLabel="Post reply" cancelLabel="Cancel" onpost={fail} />
  </div>

  <h3>Search: comment matches (under the page results), and comments only</h3>
  <div class="stack">
    <SearchCommentHits comments={hits} />
    <SearchResults status="ready" query="deploy" results={[]} comments={hits} />
  </div>

  <h3>Files: viewer (no Attach file; drop a file here for the viewer line), editor, attached</h3>
  <div class="stack">
    <CommentComposer label="Add a comment" {me} onpost={ok} />
    <CommentComposer label="Add a comment" {me} attach={editorBox} onpost={ok} />
    <CommentComposer label="Add a comment" {me} attach={editorBox} bind:value={attached} note="Attached rollout-plan.pdf to this page and linked it in your comment." onpost={ok} />
  </div>

  <h3>Files: uploading, too large, upload failed, posting during an upload</h3>
  <div class="stack">
    <CommentComposer label="Add a comment" {me} attach={editorBox} bind:uploads={uploading} onpost={ok} />
    <CommentComposer label="Add a comment" {me} attach={editorBox} bind:uploads={tooLarge} onpost={ok} />
    <CommentComposer label="Add a comment" {me} attach={editorBox} bind:uploads={upFailed} onpost={ok} />
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  h3 {
    margin: var(--s-3) 0 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .switch {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--t-ui);
    color: var(--ink);
  }
</style>
