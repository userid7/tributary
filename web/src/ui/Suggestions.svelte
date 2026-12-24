<script>
  import Avatar from './Avatar.svelte'

  // A listbox popover that a text field drives (a combobox pattern): focus stays in the field,
  // which points at the active row with aria-activedescendant. Row `i` has the id `${id}-${i}`.
  // options: { id, label, detail, note, group }; the first row of each new `group` gets its label.
  // `avatars` off gives plain text rows (page titles). `lead(option)` is an optional snippet drawn before
  // the text (the ticket type icon and key in the [[ picker).
  let {
    label,
    id,
    options = [],
    active = 0,
    status = 'ready',
    emptyText = '',
    loadingText = '',
    errorText = '',
    avatars = true,
    onpick = undefined,
    lead = undefined,
  } = $props()
</script>

<div class="pop">
  {#if status === 'loading'}
    <p class="msg" role="status">{loadingText}</p>
  {:else if status === 'error'}
    <p class="msg error" role="alert">{errorText}</p>
  {:else if options.length === 0}
    <p class="msg" role="status">{emptyText}</p>
  {:else}
    <ul class="list" role="listbox" aria-label={label} {id}>
      {#each options as option, i (option.id)}
        {#if option.group && option.group !== options[i - 1]?.group}
          <li class="group" role="presentation">{option.group}</li>
        {/if}
        <!-- Keyboard use goes through the field (ArrowUp, ArrowDown, Enter); a click is the pointer's way. -->
        <li
          class="option"
          role="option"
          id={`${id}-${i}`}
          aria-selected={i === active}
          data-active={i === active ? 'true' : undefined}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => onpick?.(option)}
        >
          {#if avatars}<Avatar name={option.label} decorative />{/if}
          {#if lead}{@render lead(option)}{/if}
          <span class="text">
            <span class="line">
              <span class="label">{option.label}</span>
              {#if option.detail}<span class="detail">{option.detail}</span>{/if}
            </span>
            {#if option.note}<span class="note">{option.note}</span>{/if}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .pop {
    position: absolute;
    z-index: 30;
    top: 100%;
    left: 0;
    width: min(100%, var(--suggest-w));
    max-height: var(--suggest-max-h);
    overflow-y: auto;
    margin-top: var(--s-1);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: var(--s-1);
  }

  .msg {
    margin: 0;
    padding: var(--s-3);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  .msg.error {
    color: var(--del-ink);
  }

  .group {
    padding: var(--s-2) var(--s-2) var(--s-1);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .option {
    display: flex;
    align-items: flex-start;
    gap: var(--s-2);
    min-height: var(--row-h);
    padding: var(--s-1) var(--s-2);
    border-radius: var(--r-2);
    cursor: pointer;
  }

  .option:hover,
  .option[data-active='true'] {
    background: var(--hover);
  }

  .option[data-active='true'] {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--s-2);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .label {
    font-weight: 600;
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .detail {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .note {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  @media (pointer: coarse) {
    .option {
      min-height: var(--touch-target);
      align-items: center;
    }
  }
</style>
