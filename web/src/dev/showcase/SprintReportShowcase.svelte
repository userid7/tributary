<script>
  import Burndown from '../../parts/Burndown.svelte'

  const sprint = { id: 14, name: 'Sprint 14', starts_on: '2026-12-14', ends_on: '2026-12-25', state: 'active' }
  const totals = { tickets: 11, done_tickets: 4, points: 30, done_points: 9 }
  const dates = ['14', '15', '16', '17', '18', '19', '20', '21', '22', '23', '24', '25'].map((d) => `2026-12-${d}`)
  const ideal = dates.map((date, i) => ({ date, remaining: Math.round((30 - (i * 30) / 11) * 10) / 10 }))
  const days = [30, 30, 27, 27, 21, 21].map((remaining, i) => ({ date: dates[i], remaining }))
  const data = { unit: 'points', total: 30, days, ideal }
  const counted = { unit: 'count', total: 11, days: [11, 11, 9, 8, 8, 6].map((remaining, i) => ({ date: dates[i], remaining })), ideal: ideal.map((p, i) => ({ ...p, remaining: Math.round(11 - (i * 11) / 11) })) }
  const ahead = { ...data, days: [30, 24, 18, 12, 6, 0].map((remaining, i) => ({ date: dates[i], remaining })) }
  const planned = { ...sprint, state: 'planned', starts_on: '2027-01-04', ends_on: '2027-01-15' }
</script>

<section class="panel">
  <h2>Burndown (DESIGN 5.25)</h2>
  <p class="note">Sample content, drawn at the width of its box. Resize the window to see the labels thin out. "Show as table" swaps in the numbers.</p>

  <div class="group">
    <h3>Points left, mid-sprint (today is Dec 19)</h3>
    <Burndown {sprint} {data} {totals} today="2026-12-19" />
  </div>
  <div class="group">
    <h3>Tickets left (no points: the note says so)</h3>
    <Burndown {sprint} data={counted} totals={{ ...totals, points: 0 }} today="2026-12-19" />
  </div>
  <div class="group">
    <h3>Finished early: the two end labels would collide, so they are pushed apart</h3>
    <Burndown {sprint} data={{ ...ahead, ideal: ideal.map((p, i) => (i < 6 ? p : { ...p, remaining: 0 })) }} {totals} today="2026-12-19" />
  </div>
  <div class="group">
    <h3>Not started, no dates, loading, error</h3>
    <Burndown sprint={planned} status="notstarted" />
    <Burndown sprint={{ ...planned, starts_on: null, ends_on: null }} status="nodates" />
    <Burndown {sprint} status="loading" />
    <Burndown {sprint} status="error" onretry={() => {}} />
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
</style>
