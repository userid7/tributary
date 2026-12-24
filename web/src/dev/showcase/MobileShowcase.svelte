<script>
  import FilterSheet from '../../parts/FilterSheet.svelte'
  import PageActions from '../../parts/PageActions.svelte'
  import PageContent from '../../parts/PageContent.svelte'
  import Breadcrumbs from '../../parts/Breadcrumbs.svelte'
  import AgentMarker from '../../parts/AgentMarker.svelte'
  import ActorLine from '../../parts/ActorLine.svelte'
  import Select from '../../ui/Select.svelte'
  import Switch from '../../ui/Switch.svelte'
  import { narrow } from '../../app/viewport.svelte.js'

  // The phone and tablet folds (DESIGN 7): the Filters button and sheet, the page's More menu, task boxes,
  // the agent marker's visible name. Sample content; the real screens switch under 800 px.
  let folded = $state(narrow.on)
  const noop = () => {}
  const tasks =
    '<ul class="contains-task-list"><li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" data-line="1" disabled="" /> Book the room</li>' +
    '<li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" data-line="2" checked="" disabled="" /> Send the agenda<ul class="contains-task-list"><li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" data-line="3" disabled="" /> Attach the budget</li></ul></li></ul>'
  const categories = [{ value: 'open', label: 'Open tickets' }, { value: 'done', label: 'Done' }]
</script>

<section class="panel">
  <h2>Phones and tablets (DESIGN 7)</h2>

  <div class="group">
    <h3>Filters button, nothing on</h3>
    <FilterSheet filters={{ category: 'open' }} label="Ticket filters">
      <Select label="Show" options={categories} value="open" />
    </FilterSheet>
  </div>
  <div class="group">
    <h3>Filters button, two on (the sheet opens on tap)</h3>
    <FilterSheet filters={{ category: 'done', type: 'bug' }} label="Ticket filters" onclear={() => {}}>
      <Select label="Show" options={categories} value="done" />
    </FilterSheet>
  </div>

  <div class="group">
    <h3>Page actions (the switch folds them like a screen under 800 px)</h3>
    <Switch label="Narrow layout" bind:checked={folded} onchange={(on) => (narrow.on = on)} />
    <div class="row"><PageActions page={{ id: 1, watching: false }} spaceKey="eng" canEdit watchLabel="Watch" attachLabel="Attach file" onwatch={noop} onattach={noop} onfiles={noop} pagePath="/s/eng/p/1-deploys" onmove={noop} ondelete={noop} /></div>
    <h3>Viewer, watching</h3>
    <div class="row"><PageActions page={{ id: 1, watching: true }} spaceKey="eng" canEdit={false} watchLabel="Watch" attachLabel="Attach file" onwatch={noop} onattach={noop} onfiles={noop} pagePath="/s/eng/p/1-deploys" onmove={noop} ondelete={noop} /></div>
  </div>

  <div class="group">
    <h3>Task boxes, an editor (tick saves; here it always succeeds)</h3>
    <PageContent html={tasks} ontoggle={async () => true} />
    <h3>Task boxes, a refused save (the box goes back)</h3>
    <PageContent html={tasks} ontoggle={async () => false} />
    <h3>Task boxes, a viewer (disabled)</h3>
    <PageContent html={tasks} />
  </div>

  <div class="group">
    <h3>Breadcrumbs, the space by name (the key shows until the name loads)</h3>
    <Breadcrumbs label="Breadcrumbs" items={[{ label: 'eng', space: true, href: '/s/eng' }, { label: 'Runbooks', href: '/s/eng/p/3-runbooks' }, { label: 'Deploys' }]} />
  </div>

  <div class="group">
    <h3>Agent marker with its visible name, and the compact icon alone</h3>
    <div class="row">
      <AgentMarker keyName="Claude Code" owner="Bayu Santoso" />
      <AgentMarker keyName="Claude Code" owner="Bayu Santoso" compact />
      <AgentMarker keyName="A very long key name for a build agent that keeps going" owner="Bayu Santoso" />
    </div>
    <h3>Byline: the name, the key and the version link</h3>
    <ActorLine prefix="Edited by" name="Bayu Santoso" via="Claude Code" version={3} versionHref="/s/eng/p/1-deploys/diff?to=3" at={1766000000} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-top: var(--s-5);
  }
</style>
