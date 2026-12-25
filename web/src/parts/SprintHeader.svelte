<script>
  import Breadcrumbs from './Breadcrumbs.svelte'
  import Icon from '../ui/Icon.svelte'
  import Button from '../ui/Button.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import { go } from '../app/router.svelte.js'
  import { narrow } from '../app/viewport.svelte.js'
  import { dateRange, longDay, daysLeft } from '../app/board.js'
  import { header as t } from '../app/strings/sprints.js'

  // The top of the board and the sprint report (DESIGN 5.25): breadcrumbs, the sprint name as the h1
  // (or "All open tickets" when `sprint` is null), then one line with the dates, the goal, the progress
  // and the days left. `totals` is { tickets, done_tickets, points, done_points }. Editors get Complete
  // sprint on a running sprint (`oncomplete`) and Create ticket (`oncreate`); `reportHref` adds a link
  // to the sprint report. `current` names the screen in the breadcrumbs. Under 800 px Complete sprint and
  // Sprint report sit in a More menu after Create ticket (DESIGN 7.1 P9); the goal shows on the report, so it
  // leaves the line only where the report is one tap away (the board).
  let { spaceKey, sprint = null, totals = null, canEdit = false, current, oncomplete = undefined, oncreate = undefined, reportHref = undefined } = $props()

  let base = $derived(`/s/${encodeURIComponent(spaceKey)}`)
  let crumbs = $derived([{ label: spaceKey, space: true, href: base }, { label: t.tickets, href: `${base}/tickets` }, { label: current }])
  let left = $derived(sprint?.state === 'active' && sprint.ends_on ? daysLeft(sprint.ends_on) : null)
  let ended = $derived(left !== null && left < 0)
  let range = $derived(sprint ? dateRange(sprint.starts_on, sprint.ends_on) : null)
  let completes = $derived(canEdit && sprint?.state === 'active' && Boolean(oncomplete))
  let progress = $derived(
    !totals ? null : totals.points > 0 ? t.progress(totals.tickets, totals.done_points, totals.points) : t.progressCount(totals.tickets, totals.done_tickets),
  )
</script>

<header class="head">
  <Breadcrumbs items={crumbs} label={t.breadcrumbs} />
  <div class="row">
    <div class="who">
      <h1 class="title">{sprint ? sprint.name : t.allOpen}</h1>
      {#if sprint}
        <p class="line">
          <span class="dates" data-ended={ended ? 'true' : undefined}>
            <Icon name="clock" size={14} />
            {#if ended}{t.endedOn(longDay(sprint.ends_on))}{:else if range}{range}{:else}{t.noDates}{/if}
          </span>
          {#if sprint.state === 'planned'}<span>{t.planned}</span>{:else if sprint.state === 'closed'}<span>{t.closed}</span>{/if}
          {#if left !== null && !ended}<span>{t.daysLeft(left)}</span>{/if}
          {#if sprint.goal && !(narrow.on && reportHref)}<span class="goal">{sprint.goal}</span>{/if}
          {#if progress}<span>{progress}</span>{/if}
          {#if reportHref && !narrow.on}<a class="link" href={reportHref}>{t.report}</a>{/if}
        </p>
      {:else}
        <p class="line"><span>{t.noSprint}<a class="link" href={`${base}/tickets/backlog`}>{t.backlogLink}</a>.</span></p>
      {/if}
    </div>
    <div class="actions">
      {#if completes && !narrow.on}<Button onclick={oncomplete}>{t.complete}</Button>{/if}
      {#if canEdit && oncreate}<Button variant="primary" onclick={oncreate}>{t.createTicket}</Button>{/if}
      {#if narrow.on && (completes || reportHref)}
        <Menu label={t.more}>
          {#if completes}<MenuItem onclick={oncomplete}>{t.complete}</MenuItem>{/if}
          {#if reportHref}<MenuItem onclick={() => go(reportHref)}>{t.report}</MenuItem>{/if}
        </Menu>
      {/if}
    </div>
  </div>
</header>

<style>
  .head {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .who {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    min-width: 0;
  }

  .title {
    margin: 0;
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  @media (max-width: 639px) {
    .title {
      font-size: var(--t-h2);
      line-height: var(--t-h2-lh);
      letter-spacing: var(--t-h2-ls);
    }
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1) var(--s-3);
    margin: 0;
    color: var(--ink-muted);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .dates {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    color: var(--ink);
  }

  .dates[data-ended='true'] {
    color: var(--del-ink);
  }

  .goal {
    overflow-wrap: anywhere;
  }

  .link {
    color: var(--action);
    text-decoration: none;
  }

  .link:hover {
    text-decoration: underline;
  }

  .link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
