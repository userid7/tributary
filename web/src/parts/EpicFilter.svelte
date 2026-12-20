<script>
  import Select from '../ui/Select.svelte'
  import { fetchEpics } from '../app/ticketLookups.js'
  import { filters as t } from '../app/strings/ticketList.js'

  // The "Epic" filter of the list and the board: any epic, none, or one epic by key and title. The
  // options are read once when the filter row mounts (`epics` skips the read, for the Showcase).
  // `value` is what the address holds: '', `none` or an epic key.
  let { spaceKey, value = '', onchange, epics = undefined } = $props()

  let loaded = $state([])
  $effect(() => {
    if (epics) return
    let live = true
    fetchEpics(spaceKey).then((res) => live && res.ok && (loaded = res.rows))
    return () => (live = false)
  })

  let options = $derived.by(() => {
    const rows = epics ?? loaded
    const list = [{ value: '', label: t.anyEpic }, { value: 'none', label: t.noEpic }, ...rows.map((e) => ({ value: e.key, label: `${e.key} ${e.title}` }))]
    // Until the epics arrive the address's own choice still shows.
    return value && !list.some((o) => o.value === value) ? [...list, { value, label: value }] : list
  })
</script>

<Select label={t.epic} {options} {value} {onchange} />
