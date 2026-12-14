<script>
  import ActorLine from '../../parts/ActorLine.svelte'
  import Breadcrumbs from '../../parts/Breadcrumbs.svelte'
  import { actor } from '../../app/strings/pages.js'

  // Sample content, not real people.
  const now = Math.floor(Date.now() / 1000)
  const trail = [
    { label: 'eng', href: '/_showcase' },
    { label: 'Runbooks', href: '/_showcase' },
    { label: 'Deploying the API' },
  ]
</script>

<section class="panel">
  <h2>Page header</h2>
  <p class="note">Breadcrumbs and the actor line (DESIGN 5.3). Sample content.</p>

  <div class="group">
    <h3>Breadcrumbs, nested page</h3>
    <Breadcrumbs items={trail} label="Breadcrumbs" />
  </div>

  <div class="group">
    <h3>Breadcrumbs, top-level page</h3>
    <Breadcrumbs items={[trail[0], { label: 'Runbooks' }]} label="Breadcrumbs" />
  </div>

  <div class="group">
    <h3>ActorLine, person, version 1</h3>
    <ActorLine prefix={actor.created} name="Alex (sample)" version={1} at={now - 90} />
  </div>

  <div class="group">
    <h3>ActorLine, agent edit with a version link</h3>
    <ActorLine
      prefix={actor.edited}
      name="Blake (sample)"
      viaLabel={actor.via('Claude Code')}
      version={14}
      versionHref="/_showcase"
      at={now - 7200}
    />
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

  h2,
  h3 {
    margin: 0;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
