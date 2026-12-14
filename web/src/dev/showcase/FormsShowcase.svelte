<script>
  import ReadonlyField from '../../ui/ReadonlyField.svelte'
  import Textarea from '../../ui/Textarea.svelte'
  import Select from '../../ui/Select.svelte'
  import Switch from '../../ui/Switch.svelte'
  import ChoiceGroup from '../../ui/ChoiceGroup.svelte'
  import CopyButton from '../../ui/CopyButton.svelte'
  import EmptyState from '../../ui/EmptyState.svelte'
  import ErrorState from '../../ui/ErrorState.svelte'
  import Loading from '../../ui/Loading.svelte'
  import Button from '../../ui/Button.svelte'

  let summary = $state('')
  let bio = $state('Maintains the deployment runbooks.')
  let role = $state('editor')
  let space = $state('eng')
  let watchSpace = $state(false)
  let allowAgents = $state(true)
  let themeChoice = $state('system')
  let agentChoice = $state('claude')
  let loadingRun = $state(0)
  let retryMessage = $state('')
</script>

<section class="panel">
  <h2>ReadonlyField</h2>
  <p class="note">
    Plain text under a visible label for uneditable values such as usernames or space keys. Never a disabled input.
  </p>
  <div class="grid">
    <ReadonlyField label="Role" value="Space admin" />
    <ReadonlyField
      label="Space key"
      value="eng"
      mono
      hint="Space keys are permanent after creation."
    />
  </div>
</section>

<section class="panel">
  <h2>Textarea</h2>
  <p class="note">
    Multi-line input sharing Input label, hint, error (aria-describedby), hover, focus, and disabled states.
  </p>
  <div class="grid">
    <Textarea
      label="Summary of changes"
      placeholder="Describe what changed in this version"
      bind:value={summary}
    />
    <Textarea
      label="Space description"
      bind:value={bio}
      hint="Shown on the space home screen."
    />
    <Textarea
      label="Release notes"
      value="Too short"
      hint="Visible to everyone in the space."
      error="Enter at least 20 characters."
    />
    <Textarea
      label="Archived note"
      value="Locked after migration."
      disabled
    />
  </div>
</section>

<section class="panel">
  <h2>Select</h2>
  <p class="note">
    Native select with visible label, hover, focus ring, hint, error, and disabled states.
  </p>
  <div class="grid">
    <Select
      label="Default role"
      bind:value={role}
      options={[
        { value: 'viewer', label: 'Viewer' },
        { value: 'editor', label: 'Editor' },
        { value: 'admin', label: 'Admin' },
      ]}
      hint="Applies to new members added by invite."
    />
    <Select
      label="Destination space"
      bind:value={space}
      options={[
        { value: 'eng', label: 'Engineering' },
        { value: 'ops', label: 'Operations' },
        { value: 'hr', label: 'People (locked)', disabled: true },
      ]}
      error="Choose a space with write access."
    />
    <Select
      label="Locked space"
      value="eng"
      options={[{ value: 'eng', label: 'Engineering' }]}
      disabled
    />
  </div>
</section>

<section class="panel">
  <h2>Switch</h2>
  <p class="note">
    Button with role="switch", aria-checked, Space key toggle, visible On or Off word, and disabled describedBy note.
  </p>
  <div class="grid">
    <Switch label="Watch this space" bind:checked={watchSpace} />
    <Switch label="Allow agent edits" bind:checked={allowAgents} />
    <div class="group">
      <Switch
        label="Site admin"
        checked={true}
        disabled
        describedBy="own-admin-note"
      />
      <p id="own-admin-note" class="note">
        You cannot remove your own site admin access.
      </p>
    </div>
  </div>
</section>

<section class="panel">
  <h2>ChoiceGroup</h2>
  <p class="note">
    Radiogroup with arrow-key movement, Home and End navigation, roving tabindex, disabled options, and error state.
  </p>
  <div class="group">
    <ChoiceGroup
      label="Theme"
      bind:value={themeChoice}
      options={[
        { value: 'system', label: 'System' },
        { value: 'light', label: 'Light' },
        { value: 'dark', label: 'Dark' },
      ]}
      hint="Applies immediately."
    />
    <ChoiceGroup
      label="Agent client"
      bind:value={agentChoice}
      options={[
        { value: 'claude', label: 'Claude Code' },
        { value: 'codex', label: 'Codex (unavailable)', disabled: true },
        { value: 'cursor', label: 'Cursor' },
      ]}
    />
    <ChoiceGroup
      label="Sync mode"
      value="manual"
      options={['manual', 'scheduled']}
      error="Scheduled sync requires an active API key."
    />
    <ChoiceGroup
      label="Locked choice"
      value="read"
      options={[
        { value: 'read', label: 'Read' },
        { value: 'write', label: 'Write' },
      ]}
      disabled
    />
  </div>
</section>

<section class="panel">
  <h2>CopyButton</h2>
  <p class="note">
    Calls navigator.clipboard.writeText, shows "Copied" for 1.5 s, and announces it politely.
  </p>
  <div class="row">
    <CopyButton text="https://wiki.example.com/eng/deploy" variant="ghost" />
    <CopyButton
      text="trib_example_key_01"
      label="Copy key"
      copiedLabel="Copied"
      variant="primary"
    />
    <CopyButton text="readonly" label="Copy token" variant="secondary" />
    <CopyButton text="disabled" label="Copy disabled" variant="secondary" disabled />
  </div>
</section>

<section class="panel">
  <h2>EmptyState and ErrorState</h2>
  <p class="note">
    Each state names the cause and one next action.
  </p>
  <div class="group">
    <h3>EmptyState</h3>
    <EmptyState
      title="No pages yet"
      cause="This space has no pages yet."
      action={{
        label: 'Create the first page',
        variant: 'primary',
        onclick: () => (retryMessage = 'Started creating a page.'),
      }}
    />
    <EmptyState
      cause="You do not have any spaces yet."
      action="Ask a site admin for access."
    />
    <h3>ErrorState</h3>
    <ErrorState
      title="Couldn't load pages"
      cause="Check your connection, or check that the server is running."
      action={{
        label: 'Try again',
        onclick: () => (retryMessage = 'Retried loading pages.'),
      }}
    />
    {#if retryMessage}
      <p class="note">{retryMessage}</p>
    {/if}
  </div>
</section>

<section class="panel">
  <h2>Loading</h2>
  <p class="note">
    Hidden for the first 300 ms so fast loads never flash. Static indicators with no shimmer or pulsing.
  </p>
  <div class="row">
    <Button variant="secondary" size="mini" onclick={() => (loadingRun += 1)}>
      Replay 300 ms delay
    </Button>
  </div>
  {#key loadingRun}
    <div class="group">
      <Loading label="Loading your profile..." />
      <Loading label="Loading spaces..." variant="rows" rows={3} />
    </div>
  {/key}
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
    margin: 0;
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

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--s-4);
  }
</style>
