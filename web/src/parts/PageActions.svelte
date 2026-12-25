<script>
  import Button from '../ui/Button.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import WatchButton from './WatchButton.svelte'
  import MenuLink from './MenuLink.svelte'
  import { api } from '../app/api.js'
  import { inline } from '../app/inlineSelection.svelte.js'
  import { go } from '../app/router.svelte.js'
  import { refreshTree } from '../app/spaceTree.svelte.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { narrow } from '../app/viewport.svelte.js'
  import { pageView as pv } from '../app/strings/pages.js'
  import { actions as t } from '../app/strings/pageActions.js'

  // The page view's title-row actions (DESIGN 7.1 S2, D2). Page imports this alongside its data fetch, so it
  // is there when the title row renders and the Page first load stays in budget (FRONTEND rule 11). Wide: Watch,
  // More, Edit page. Under 800 px: Edit page and More, with Watch as its first item. History, New page, Move
  // to, Move to trash and Edit page show only when `pagePath` is given; `onmove` and `ondelete` open Page's dialogs.
  let { page, spaceKey, canEdit, watchLabel, watchingLabel = undefined, attachLabel, onwatch, onattach, onfiles, pagePath = undefined, onmove = undefined, ondelete = undefined } = $props()
  let busy = $state(false)
  let input = $state(null)
  let base = $derived(`/s/${encodeURIComponent(spaceKey)}`)

  async function toggle() {
    if (busy) return
    busy = true
    const { setWatch } = await import('../app/watch.js')
    const url = `/api/spaces/${encodeURIComponent(spaceKey)}/pages/${page.id}/watch`
    const next = await setWatch(url, !page.watching, page.watchers)
    if (next) onwatch(next)
    busy = false
  }

  async function toggleTemplate() {
    const on = !page.template
    const res = await api.put(`/api/spaces/${encodeURIComponent(spaceKey)}/pages/${page.id}/template`, { template: on })
    if (!res.ok) return pushToast({ message: t.templateFailed })
    onwatch({ template: res.data.page.template })
    refreshTree(spaceKey)
    pushToast({ message: (on ? t.templateOn : t.templateOff)(page.title) })
  }

  // Print (Ctrl+P too), DESIGN 5.24a: only while printing, a line with the version and date goes under the
  // title, links carry their full address for print.css, and the light theme is on.
  $effect(() => {
    const line = document.createElement('p')
    line.className = 'print-meta'
    const root = document.documentElement
    let theme
    const before = () => {
      line.textContent = t.printLine(page.version, page.updated_at)
      document.querySelector('.title-row')?.after(line)
      for (const a of document.querySelectorAll('.content a[href]:not(.wikilink-missing):not([href^="#"])')) {
        a.dataset.printHref = new URL(a.getAttribute('href'), location.href).href
      }
      theme = root.dataset.theme
      root.dataset.theme = 'light'
    }
    const after = () => {
      line.remove()
      for (const a of document.querySelectorAll('[data-print-href]')) delete a.dataset.printHref
      if (theme !== undefined) root.dataset.theme = theme
      theme = undefined
    }
    addEventListener('beforeprint', before)
    addEventListener('afterprint', after)
    return () => {
      removeEventListener('beforeprint', before)
      removeEventListener('afterprint', after)
      after()
    }
  })

  function attach() {
    onattach()
    input?.click()
  }

  function pick(event) {
    const files = Array.from(event.currentTarget.files ?? [])
    event.currentTarget.value = ''
    if (files.length > 0) onfiles(files)
  }
</script>

{#snippet edit()}
  {#if canEdit && pagePath}<Button variant="primary" href={`${pagePath}/edit`}>{pv.edit}</Button>{/if}
{/snippet}
{#if narrow.on}{@render edit()}{:else}<WatchButton watching={Boolean(page.watching)} {busy} label={watchLabel} onLabel={watchingLabel} ontoggle={toggle} />{/if}
<Menu label={t.more} variant={narrow.on ? 'secondary' : 'ghost'} align="end">
  {#if narrow.on}<MenuItem onclick={toggle}>{page.watching ? t.stopWatching : watchLabel}</MenuItem>{/if}
  {#if pagePath}<MenuItem onclick={() => go(`${pagePath}/history`)}>{pv.history}</MenuItem>{/if}
  {#if canEdit}
    <MenuItem onclick={attach}>{attachLabel}</MenuItem>
    {#if pagePath}
      <MenuItem onclick={onmove}>{pv.moveTo}</MenuItem>
      <MenuItem onclick={() => go(`${base}/new?parent=${page.id}`)}>{pv.newPage}</MenuItem>
    {/if}
    <MenuItem onclick={toggleTemplate}>{page.template ? t.stopTemplate : t.useTemplate}</MenuItem>
  {/if}
  <MenuLink href={`/api/spaces/${encodeURIComponent(spaceKey)}/pages/${page.id}/markdown`} download>{t.downloadMarkdown}</MenuLink>
  <MenuItem onclick={() => print()}>{t.print}</MenuItem>
  {#if inline.anchor}
    <MenuItem onclick={() => inline.compose++}><span>{t.commentOnSelection} <span class="keys-only">{t.commentShortcut}</span></span></MenuItem>
  {/if}
  {#if canEdit && pagePath}<MenuItem danger onclick={ondelete}>{pv.moveToTrash}</MenuItem>{/if}
</Menu>
{#if !narrow.on}{@render edit()}{/if}
{#if canEdit}<input bind:this={input} type="file" multiple class="sr-file" onchange={pick} aria-hidden="true" tabindex="-1" />{/if}

<style>
  .sr-file {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
