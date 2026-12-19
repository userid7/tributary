<script>
  import AgentMarker from '../../parts/AgentMarker.svelte'
  import ActorLine from '../../parts/ActorLine.svelte'

  const now = Math.floor(Date.now() / 1000)
</script>

<section class="panel">
  <h2>AgentMarker (DESIGN 5.3)</h2>
  <p class="note">
    Key mark after an actor name for changes made through an API key. Hover, focus or tap to see the key name; Escape or blur closes. Sample content.
  </p>

  <div class="group">
    <h3>At rest (hover or focus with Tab, or tap to pin)</h3>
    <p class="sample-line">
      <span>Blake (sample)</span>
      <AgentMarker keyName="Claude Code" owner="Blake (sample)" />
    </p>
  </div>

  <div class="group">
    <h3>Own API key (isMe)</h3>
    <ActorLine
      prefix="Edited by"
      name="Hanan (sample)"
      via="Codex"
      isMe={true}
      version={14}
      at={now - 7200}
    />
  </div>

  <div class="group">
    <h3>With audit log client line</h3>
    <p class="sample-line">
      <span>Alex (sample)</span>
      <AgentMarker keyName="Claude Code" owner="Alex (sample)" client="claude-code 2.1.4" />
    </p>
  </div>

  <div class="group">
    <h3>On an unread inbox row (--accent-tint)</h3>
    <div class="surface-unread">
      <span>Rina (sample)</span>
      <AgentMarker keyName="Claude Code" owner="Rina (sample)" />
      <span class="muted">edited Release checklist</span>
    </div>
  </div>

  <div class="group">
    <h3>On a highlighted comment (--sel-bg)</h3>
    <div class="surface-highlight">
      <span>Bayu (sample)</span>
      <AgentMarker keyName="Cursor Agent" owner="Bayu (sample)" />
      <span class="muted">replied</span>
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2,
  h3 {
    margin: 0;
  }

  h2 {
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    font-weight: 600;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .sample-line,
  .surface-unread,
  .surface-highlight {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    padding: var(--s-2) var(--s-3);
    border-radius: var(--r-2);
    font-size: var(--t-ui);
  }

  .surface-unread {
    background: var(--accent-tint);
  }

  .surface-highlight {
    background: var(--sel-bg);
  }

  .muted {
    color: var(--ink-muted);
  }
</style>
