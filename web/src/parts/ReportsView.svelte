<script>
  import TicketsHead from './TicketsHead.svelte'
  import ReportCard from './ReportCard.svelte'
  import { velocity as v, flow as f } from '../app/strings/reports.js'

  // The Reports tab (SPEC 17.9): velocity and cumulative flow, one card each.
  let { spaceKey } = $props()
</script>

<TicketsHead {spaceKey} current="reports" heading="Reports" />
<ReportCard title={v.title} status="loading" loading={v.loading} />
<ReportCard title={f.title} status="loading" loading={f.loading} />
