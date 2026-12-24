<script>
  import { untrack } from 'svelte'
  import TicketsHead from './TicketsHead.svelte'
  import ReportCard from './ReportCard.svelte'
  import VelocityChart from './VelocityChart.svelte'
  import { api } from '../app/api.js'
  import { spaceApi } from '../app/board.js'
  import { flow as f } from '../app/strings/reports.js'

  // The Reports tab (SPEC 17.9): velocity and cumulative flow, one card each. Each loads on its own, so
  // one failing report leaves the other readable.
  let { spaceKey } = $props()

  let velocity = $state(null)
  let velocityStatus = $state('loading') // loading, ready, error

  async function loadVelocity() {
    velocityStatus = 'loading'
    const res = await api.get(`${spaceApi(spaceKey)}/reports/velocity`)
    if (res.ok) velocity = res.data
    velocityStatus = res.ok ? 'ready' : 'error'
  }

  $effect(() => {
    spaceKey
    untrack(loadVelocity)
  })
</script>

<TicketsHead {spaceKey} current="reports" heading="Reports" />
<VelocityChart data={velocity} status={velocityStatus} onretry={loadVelocity} backlogHref={`/s/${encodeURIComponent(spaceKey)}/tickets/backlog`} />
<ReportCard title={f.title} status="loading" loading={f.loading} />
