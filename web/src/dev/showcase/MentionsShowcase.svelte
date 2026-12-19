<script>
  import { onMount } from 'svelte'
  import Suggestions from '../../ui/Suggestions.svelte'
  import MentionPicker from '../../parts/MentionPicker.svelte'
  import MentionWarning from '../../parts/MentionWarning.svelte'
  import CommentComposer from '../../parts/CommentComposer.svelte'
  import Loading from '../../ui/Loading.svelte'
  import { toolbar } from '../../app/strings/editor.js'

  const people = [
    { username: 'rina', display_name: 'Rina Putri', can_see: true },
    { username: 'bayu', display_name: 'Bayu Santoso', can_see: true },
    { username: 'ayu', display_name: 'Ayu Pratiwi', can_see: false },
  ]
  const everyone = [{ username: 'alice', display_name: 'Alice Wong', can_see: true }, ...people]
  const lookup = {
    spaceName: 'Engineering',
    search: async (query) => ({
      ok: true,
      people: people.filter((p) => p.username.includes(query.toLowerCase()) || p.display_name.toLowerCase().includes(query.toLowerCase())),
    }),
  }
  const failing = { spaceName: 'Engineering', search: async () => ({ ok: false, people: [] }) }
  const slow = { spaceName: 'Engineering', search: () => new Promise(() => {}) }
  const me = { id: 1, username: 'alice', display_name: 'Alice Wong' }
  let value = $state('Thanks ')
  let Editor = $state(null)
  onMount(() => import('../../editor/Editor.svelte').then((m) => (Editor = m.default)))
</script>

<section class="panel">
  <h2>Mentions (DESIGN 5.9, 5.24)</h2>
  <p class="note">
    Type @ in a comment box or in the editor. People who can see the space come first; the rest sit under a group label. Arrow keys, Enter or Tab pick, Escape closes.
  </p>

  <h3>Suggestions (primitive): ready, loading, empty, error</h3>
  <div class="row">
    <div class="anchor"><Suggestions id="s1" label="Options" active={1} options={[{ id: 'a', label: 'Rina Putri', detail: '@rina' }, { id: 'b', label: 'Bayu Santoso', detail: '@bayu' }]} /></div>
    <div class="anchor"><Suggestions id="s2" label="Options" status="loading" loadingText="Finding people…" /></div>
    <div class="anchor"><Suggestions id="s3" label="Options" emptyText={'No one called "zz". Check the spelling, or keep typing.'} /></div>
    <div class="anchor"><Suggestions id="s4" label="Options" status="error" errorText="Couldn't load people. Keep typing to try again, or finish the name yourself." /></div>
  </div>

  <h3>MentionPicker: grouped by who can see the space, with the second row active</h3>
  <div class="row">
    <div class="anchor tall"><MentionPicker id="p1" people={people} active={1} spaceName="Engineering" /></div>
    <div class="anchor tall"><MentionPicker id="p2" people={[]} query="zz" spaceName="Engineering" /></div>
  </div>

  <h3>MentionWarning: while writing a comment, while editing, after a save, several people</h3>
  <div class="stack">
    <MentionWarning people={[people[2]]} spaceName="Engineering" context="comment" />
    <MentionWarning people={[people[2]]} spaceName="Engineering" context="save" />
    <MentionWarning people={[people[2]]} spaceName="Engineering" context="save" done />
    <MentionWarning people={[people[2], { username: 'dewi', display_name: 'Dewi Lestari' }]} spaceName="Engineering" context="comment" done />
  </div>

  <h3>The comment box with the picker (type @ca, @, or @ay)</h3>
  <div class="stack">
    <CommentComposer label="Add a comment" bind:value {me} people={lookup} onpost={async () => ({ ok: true })} />
    <CommentComposer label="People cannot be loaded (type @)" {me} people={failing} onpost={async () => ({ ok: true })} />
    <CommentComposer label="Slow lookup (type @)" {me} people={slow} onpost={async () => ({ ok: true })} />
  </div>

  <h3>The mention chip in text: about someone else, and about you (the signed-in user is alice)</h3>
  <div class="content stack">
    <p>
      <span class="mention" data-username="rina">@rina</span> reviewed it, and
      <span class="mention mention-you" data-username="alice">@alice</span> approved it.
    </p>
  </div>

  <h3>The editor with the picker (loaded the way the edit screen loads it)</h3>
  <div class="stack">
    {#if Editor}
      <Editor markdown="Ping " labels={toolbar} mentions={lookup} />
    {:else}
      <Loading label="Loading the editor…" />
    {/if}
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

  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--s-4);
  }

  .anchor {
    position: relative;
    min-height: calc(var(--btn-h) * 4);
  }

  .anchor.tall {
    min-height: calc(var(--btn-h) * 9);
  }

  .anchor :global(.pop) {
    position: static;
    margin-top: 0;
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
</style>
