<script>
  import { tick } from 'svelte'
  import Button from './Button.svelte'

  let {
    open = $bindable(false),
    title,
    closeLabel = 'Close',
    initialFocus = undefined,
    onclose = undefined,
    sheet = false, // full screen under 800 px (DESIGN 5.25, 7.1 P11)
    children,
    footer = undefined,
  } = $props()

  const uid = $props.id()
  const titleId = `dialog-title-${uid}`

  let dialogEl = $state(null)
  let previouslyFocused = null
  let wasOpen = false

  const FOCUSABLE =
    'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])'

  function getFocusables() {
    if (!dialogEl) return []
    return Array.from(dialogEl.querySelectorAll(FOCUSABLE)).filter(
      (el) => el.getAttribute('aria-hidden') !== 'true' && !el.closest('[hidden]'),
    )
  }

  function close() {
    if (!open) return
    open = false
    onclose?.()
  }

  function handleBackdropClick(event) {
    if (event.target === event.currentTarget) {
      close()
    }
  }

  function handleKeydown(event) {
    if (!open) return
    if (event.key === 'Escape') {
      event.preventDefault()
      close()
      return
    }
    if (event.key === 'Tab') {
      const focusables = getFocusables()
      if (focusables.length === 0) {
        event.preventDefault()
        dialogEl?.focus()
        return
      }
      const first = focusables[0]
      const last = focusables[focusables.length - 1]
      const active = document.activeElement

      if (event.shiftKey) {
        if (active === first || active === dialogEl || !dialogEl?.contains(active)) {
          event.preventDefault()
          last.focus()
        }
      } else if (active === last || !dialogEl?.contains(active)) {
        event.preventDefault()
        first.focus()
      }
    }
  }

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true
      previouslyFocused =
        document.activeElement instanceof HTMLElement ? document.activeElement : null
      tick().then(() => {
        if (!open || !dialogEl) return
        const focusables = getFocusables()
        // The first field or action in the body or footer, never Close in the header (Escape and Close still work).
        const target =
          (initialFocus && dialogEl.querySelector(initialFocus)) ||
          focusables.find((el) => !el.closest('.dialog > .header')) ||
          focusables[0]
        if (target) {
          target.focus()
        } else {
          dialogEl.focus()
        }
      })
    } else if (!open && wasOpen) {
      wasOpen = false
      const target = previouslyFocused
      previouslyFocused = null
      if (target && target.isConnected) {
        target.focus()
      }
    }
  })

  $effect(() => {
    if (!open) return
    window.addEventListener('keydown', handleKeydown)
    return () => window.removeEventListener('keydown', handleKeydown)
  })
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="backdrop" data-sheet={sheet ? 'true' : undefined} onclick={handleBackdropClick}>
    <div
      bind:this={dialogEl}
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      tabindex="-1"
    >
      <div class="header">
        <h2 id={titleId} class="title">{title}</h2>
        <Button variant="ghost" size="mini" onclick={close}>{closeLabel}</Button>
      </div>
      <div class="body">
        {@render children?.()}
      </div>
      {#if footer}
        <div class="footer">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 15vh var(--s-4) var(--s-4);
    background: var(--backdrop);
  }

  .dialog {
    width: 100%;
    max-width: 560px;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
    padding: var(--s-5);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-height: calc(100dvh - 15vh - var(--s-4)); /* the body scrolls; the header and a footer stay in view */
  }

  .dialog:focus {
    outline: none;
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .title {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
    color: var(--ink);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    min-height: 0;
    overflow-y: auto;
    /* room for the focus rings the scroll box would clip, taken back by the margin */
    padding: var(--s-1);
    margin: calc(var(--s-1) * -1);
  }

  /* Outside the scrolling body, so it ends the dialog: the body scrolls above it and nothing shows under it. */
  .footer {
    padding-top: var(--s-3);
    border-top: 1px solid var(--line);
    display: flex;
    align-items: center;
    flex-wrap: wrap; /* three actions (Log out with drafts) wrap on a phone */
    justify-content: flex-end;
    gap: var(--s-2);
  }

  @media (max-width: 799px) {
    [data-sheet] {
      padding: 0;
    }

    [data-sheet] .dialog {
      max-width: none;
      height: 100dvh;
      max-height: 100dvh;
      padding: var(--s-4) var(--s-4) calc(var(--s-4) + env(safe-area-inset-bottom));
      border: 0;
      border-radius: 0;
    }

    [data-sheet] .body {
      flex: 1;
    }
  }
</style>
