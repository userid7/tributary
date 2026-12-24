<script>
  import PeoplePicker from '../../parts/PeoplePicker.svelte'

  const everyone = [
    { username: 'rina', display_name: 'Rina Putri' },
    { username: 'bayu', display_name: 'Bayu Santoso' },
    { username: 'ayu', display_name: 'Ayu Pratiwi' },
    { username: 'sam', display_name: 'Sam Rivera' },
  ]
  const lookup = async (query) => {
    const q = query.toLowerCase()
    return { ok: true, people: everyone.filter((p) => p.username.includes(q) || p.display_name.toLowerCase().includes(q)) }
  }
  const failing = async () => ({ ok: false, people: [] })
  const slow = () => new Promise(() => {})

  let picked = $state('')
  let value = $state('')
  let value2 = $state('')
  let value3 = $state('')
  let value4 = $state('')
  let value5 = $state('rina')
</script>

<section class="panel">
  <h2>People picker (DESIGN 5.24)</h2>
  <p class="note">
    Type part of a name or a username. Arrow keys move, Enter picks the highlighted row, Escape closes the list. An exact username plus
    Enter still submits the form. Used in Space settings (Members) and Administration (Group detail).
  </p>

  <h3>Idle with a hint (try "ri", "sam", then arrow keys and Enter)</h3>
  <div class="row">
    <PeoplePicker label="Username" hint="Start typing a name or a username, then pick from the list." bind:value search={lookup} onpick={(p) => (picked = p.display_name)} />
    <p class="note" role="status">{picked ? `Picked ${picked}` : 'Nobody picked yet'}</p>
  </div>

  <h3>No match (type anything, such as "zz")</h3>
  <div class="row"><PeoplePicker label="Username" bind:value={value2} search={async () => ({ ok: true, people: [] })} /></div>

  <h3>Loading (type a letter; the answer never arrives)</h3>
  <div class="row"><PeoplePicker label="Username" bind:value={value3} search={slow} /></div>

  <h3>Search failed (type a letter)</h3>
  <div class="row"><PeoplePicker label="Username" bind:value={value4} search={failing} /></div>

  <h3>With a field error from the form</h3>
  <div class="row"><PeoplePicker label="Username" bind:value={value5} error="That user does not exist or is deactivated." search={lookup} /></div>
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
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    max-width: var(--suggest-w);
    min-height: calc(var(--btn-h) * 6);
  }
</style>
