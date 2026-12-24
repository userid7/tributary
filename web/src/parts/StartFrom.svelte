<script>
  import Select from '../ui/Select.svelte'
  import Loading from '../ui/Loading.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import Button from '../ui/Button.svelte'
  import { api } from '../app/api.js'
  import { startFrom as t } from '../app/strings/startFrom.js'

  // New page's "Start from" (DESIGN 5.24a): Blank, this space's templates, then the built-ins. Picking one
  // calls `onpick(markdown)` (Blank gives ''); the screen fills the editor and saves nothing. With text the
  // person typed (`typed()`), it asks before replacing it.
  // `fetcher(spaceKey)` answers like api.get; the Showcase passes stand-ins for each state.
  let { spaceKey, typed = () => false, onpick, fetcher = (key) => api.get(`/api/spaces/${encodeURIComponent(key)}/templates`) } = $props()

  let status = $state('loading')
  let templates = $state([])
  let value = $state('blank')
  let shown = 'blank' // the choice whose text is in the editor
  let asking = $state(false)

  async function load() {
    status = 'loading'
    const res = await fetcher(spaceKey)
    if (res.ok) {
      templates = res.data.templates ?? []
      status = 'ready'
    } else {
      status = 'error'
    }
  }
  $effect(() => {
    spaceKey
    load()
  })

  let options = $derived([
    { value: 'blank', label: t.blank },
    ...templates.map((x, i) => ({ value: String(i), label: x.builtin ? t.builtIn(x.name) : x.name })),
  ])

  const textOf = (v) => (v === 'blank' ? '' : (templates[Number(v)]?.markdown ?? ''))

  function change(event) {
    value = event.currentTarget.value // the bound value may not have caught up yet
    if (value === shown) return
    if (typed()) asking = true
    else apply()
  }

  function apply() {
    asking = false
    shown = value
    onpick(textOf(value))
  }

  function keep() {
    asking = false
    value = shown
  }
</script>

<div class="start">
  <Select label={t.label} {options} bind:value hint={t.hint} onchange={change} />
  {#if status === 'loading'}
    <Loading label={t.loading} delay={300} />
  {:else if status === 'error'}
    <p class="failed" role="alert">
      {t.failed}
      <Button variant="ghost" size="mini" onclick={load}>{t.retry}</Button>
    </p>
  {/if}
  {#if asking}
    <InlineConfirm message={t.replace} confirmLabel={t.replaceLabel} cancelLabel={t.keepLabel} onConfirm={apply} onCancel={keep} />
  {/if}
</div>

<style>
  .start {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .failed {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--del-ink);
  }
</style>
