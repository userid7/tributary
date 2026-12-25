// Repeated recent changes fold into one row (DESIGN 7.1 S16). `changes` is newest first. A run is the same
// person through the same key (or none), each no more than an hour older than the run's newest change.
export function recentRuns(changes) {
  const runs = []
  for (const change of changes) {
    const run = runs[runs.length - 1]
    const head = run?.[0]
    if (head && head.actor === change.actor && (head.via ?? null) === (change.via ?? null) && head.at - change.at <= 3600) run.push(change)
    else runs.push([change])
  }
  return runs
}

// What the run did: one verb and noun when every change is alike, else just "changes". Several edits of
// one page are not "3 pages", so they count as changes too.
export function runSummary(run) {
  const kinds = new Set(run.map((c) => `${c.version === 1 ? 'created' : 'edited'} ${c.ticket ? 'tickets' : 'pages'}`))
  const distinct = new Set(run.map((c) => c.page_id)).size
  if (kinds.size !== 1 || distinct !== run.length) return { verb: 'made', noun: 'changes', count: run.length }
  const [verb, noun] = [...kinds][0].split(' ')
  return { verb, noun, count: run.length }
}
