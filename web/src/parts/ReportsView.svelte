<script>
  import { untrack } from 'svelte'
  import TicketsHead from './TicketsHead.svelte'
  import VelocityChart from './VelocityChart.svelte'
  import FlowChart from './FlowChart.svelte'
  import { api } from '../app/api.js'
  import { spaceApi, localDay } from '../app/board.js'

  // The Reports tab (SPEC 17.9): velocity and cumulative flow, one card each. Each loads on its own, so
  // one failing report leaves the other readable. The flow asks for the browser's own day, like the
  // burndown, and asks again without it when the server finds the clock a day off.
  let { spaceKey } = $props()

  let velocity = $state(null)
  let velocityStatus = $state('loading') // loading, ready, error
  let flow = $state(null)
  let flowStatus = $state('loading') // loading, ready, error
  let flowBusy = $state(false)
  let range = $state(30)
  let asked = 0

  async function loadVelocity() {
    velocityStatus = 'loading'
    const res = await api.get(`${spaceApi(spaceKey)}/reports/velocity`)
    if (res.ok) velocity = res.data
    velocityStatus = res.ok ? 'ready' : 'error'
  }

  // A new range keeps the old chart in place (busy) until its numbers arrive; only the first load shows loading.
  async function loadFlow() {
    const mine = ++asked
    flowBusy = flow !== null
    if (!flowBusy) flowStatus = 'loading'
    const url = `${spaceApi(spaceKey)}/reports/flow?days=${range}`
    let res = await api.get(`${url}&today=${localDay()}`)
    if (res.status === 400) res = await api.get(url)
    if (mine !== asked) return
    if (res.ok) flow = res.data
    flowStatus = res.ok ? 'ready' : 'error'
    flowBusy = false
  }

  function pick(days) {
    range = days
    loadFlow()
  }

  $effect(() => {
    spaceKey
    untrack(() => {
      flow = null
      loadVelocity()
      loadFlow()
    })
  })
</script>

<TicketsHead {spaceKey} current="reports" heading="Reports" />
<VelocityChart data={velocity} status={velocityStatus} onretry={loadVelocity} backlogHref={`/s/${encodeURIComponent(spaceKey)}/tickets/backlog`} />
<FlowChart data={flow} status={flowStatus} {range} onrange={pick} busy={flowBusy} onretry={loadFlow} />
