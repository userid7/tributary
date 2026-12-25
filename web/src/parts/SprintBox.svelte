<script>
  import BacklogRow from './BacklogRow.svelte'
  import QuickCreate from './QuickCreate.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import { go } from '../app/router.svelte.js'
  import { narrow } from '../app/viewport.svelte.js'
  import { totalsOf, dateRange, shortDay, today } from '../app/board.js'
  import { backlog as t } from '../app/strings/backlog.js'

  // One box of the backlog screen (DESIGN 5.25): a sprint, or the backlog itself when `sprint` is null.
  // The header has the name, the dates, the ticket count and the points; editors get Start sprint (a
  // planned sprint; disabled with the reason while another one runs: `blockedBy` names it), Complete
  // sprint (the running one) and Edit. The whole box is a drop target (`data-drop` = the sprint id, or
  // "backlog"); `over` outlines it while something is dragged over. `targetsFor` gives the Move to menu's
  // places for each row (`targetsFor(ticket)` answers [{ id, label }]); `onmove(ticket, id)` reports a menu choice.
  // Start sprint before the sprint's start date asks first; `onstartearly` is the "Start today" answer.
  // Under 800 px the header is two lines: name and state with a "⋯" menu (Edit, Start or Complete sprint,
  // Sprint report), then the dates and counts (DESIGN 7.1 P8).
  // Editors get the Create ticket row at the end when `onquick({ title, type })` is given (it answers { ok, message? }).
  let {
    sprint = null,
    tickets = [],
    canEdit = false,
    targetsFor = () => [],
    dnd = undefined,
    draggingKey = null,
    over = false,
    blockedBy = null,
    reportHref = undefined,
    onstart = undefined,
    onstartearly = undefined,
    oncomplete = undefined,
    onedit = undefined,
    onquick = undefined,
    onmove = undefined,
  } = $props()

  let id = $derived(sprint ? String(sprint.id) : 'backlog')
  let name = $derived(sprint ? sprint.name : t.backlogTitle)
  let totals = $derived(totalsOf(tickets))
  let range = $derived(sprint ? dateRange(sprint.starts_on, sprint.ends_on) : null)
  const noteId = $props.id()
  let asking = $state(false)
  const touch = window.matchMedia?.('(hover: none)').matches // nothing to drag with (DESIGN 7.1 P8)

  function start() {
    if (sprint.starts_on > today()) asking = true
    else onstart?.()
  }

  function startEarly() {
    asking = false
    onstartearly?.()
  }
</script>

<section class="box" data-drop={id} data-over={over ? 'true' : undefined} data-state={sprint?.state} aria-label={t.boxLabel(name)}>
  <header class="head">
    <h2 class="name" tabindex="-1">
      {#if reportHref}<a class="link" href={reportHref}>{name}</a>{:else}{name}{/if}
    </h2>
    {#if sprint}
      <span class="state" data-state={sprint.state}>{sprint.state === 'active' ? t.active : t.planned}</span>
    {/if}
    <span class="meta">
      {#if sprint}<span class="dates"><Icon name="clock" size={14} />{range ?? t.noDates}</span>{/if}
      <span class="count">{t.count(totals.tickets)}</span>
      {#if totals.points > 0}<span class="points">{t.points(totals.points)}</span>{/if}
    </span>
    <span class="spacer"></span>
    {#if narrow.on && sprint && (canEdit || reportHref)}
      <div class="more dots">
        <Menu label={t.moreFor(name)} variant="ghost" align="end">
          {#if canEdit}
            <MenuItem onclick={onedit}>{t.edit}</MenuItem>
            {#if sprint.state === 'planned'}
              <MenuItem disabled={blockedBy !== null} onclick={start}>{t.start}</MenuItem>
            {:else if sprint.state === 'active'}
              <MenuItem onclick={oncomplete}>{t.complete}</MenuItem>
            {/if}
          {/if}
          {#if reportHref}<MenuItem onclick={() => go(reportHref)}>{t.sprintReport}</MenuItem>{/if}
        </Menu>
      </div>
    {:else if canEdit && sprint}
      <Button variant="ghost" size="mini" onclick={onedit}>{t.edit}</Button>
      {#if sprint.state === 'planned'}
        <Button size="mini" disabled={blockedBy !== null} aria-describedby={blockedBy ? noteId : undefined} onclick={start}>{t.start}</Button>
      {:else if sprint.state === 'active'}
        <Button size="mini" onclick={oncomplete}>{t.complete}</Button>
      {/if}
    {/if}
  </header>
  {#if blockedBy && canEdit && sprint?.state === 'planned'}<p class="note" id={noteId}>{t.running(blockedBy)}</p>{/if}
  {#if asking}
    <InlineConfirm message={t.early(name, shortDay(sprint.starts_on))} confirmLabel={t.startToday} cancelLabel={t.cancel} confirmVariant="primary" onConfirm={startEarly} onCancel={() => (asking = false)} />
  {/if}
  {#if tickets.length === 0}
    <p class="empty">
      {#if sprint}{canEdit ? (touch ? t.emptySprintTouch : t.emptySprint) : t.emptySprintViewer}{:else}{canEdit ? t.emptyBacklog : t.emptyBacklogViewer}{/if}
    </p>
  {:else}
    <div class="rows">
      {#each tickets as ticket (ticket.id)}
        <BacklogRow {ticket} targets={targetsFor(ticket)} canMove={canEdit} {dnd} dragging={ticket.key === draggingKey} onmove={(to) => onmove?.(ticket, to)} />
      {/each}
    </div>
  {/if}
  {#if canEdit && onquick}<div class="quick"><QuickCreate where={name} onsubmit={onquick} /></div>{/if}
</section>

<style>
  .box {
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    background: var(--surface);
  }

  .box[data-over='true'] {
    outline: 2px solid var(--action);
    outline-offset: -1px;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--control-gap);
    padding: var(--s-2) var(--s-3);
    background: var(--chrome);
    border-radius: var(--r-3) var(--r-3) 0 0;
  }

  .name {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
  }

  .name:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .link {
    color: var(--ink);
    text-decoration: none;
  }

  .link:hover {
    color: var(--action);
    text-decoration: underline;
  }

  .link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .state {
    padding: 0 var(--s-2);
    background: var(--sunken);
    color: var(--ink-muted);
    border-radius: var(--r-1);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
  }

  .state[data-state='active'] {
    background: var(--sel-bg);
    color: var(--action);
  }

  .dates,
  .count,
  .points {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    color: var(--ink-muted);
    font-size: var(--t-small);
  }

  .points {
    font-family: var(--font-mono);
  }

  .meta {
    display: contents;
  }

  .spacer {
    flex: 1;
  }

  @media (max-width: 799px) {
    .spacer {
      display: none;
    }

    .more {
      margin-left: auto;
    }

    .box[data-state] .meta {
      display: flex;
      flex-basis: 100%;
      flex-wrap: wrap;
      order: 1;
      gap: var(--s-1) var(--s-3);
    }
  }

  .note {
    margin: 0;
    padding: var(--s-1) var(--s-3);
    background: var(--chrome);
    color: var(--ink-muted);
    font-size: var(--t-small);
  }

  .quick {
    padding: var(--s-1);
    border-top: 1px solid var(--line);
  }

  .empty {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-3);
    margin: var(--s-2);
    padding: var(--panel-pad);
    min-height: var(--col-empty-h);
    border: 1px dashed var(--line);
    border-radius: var(--r-2);
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }
</style>
