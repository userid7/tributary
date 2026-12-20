<script>
  import CopyButton from '../ui/CopyButton.svelte'

  let {
    label,
    value,
    copyLabel = 'Copy',
    copiedLabel = 'Copied',
    notice = undefined,
  } = $props()

  const uid = $props.id()
  const labelId = `secret-label-${uid}`
</script>

<div class="reveal">
  <span id={labelId} class="label">{label}</span>
  <div class="box">
    <code class="value" aria-labelledby={labelId}>{value}</code>
    <CopyButton text={value} label={copyLabel} {copiedLabel} variant="secondary" />
  </div>
  {#if notice}
    <p class="notice">{notice}</p>
  {/if}
</div>

<style>
  .reveal {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .label {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink);
  }

  .box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-3);
    background: var(--sunken);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .value {
    font-family: var(--font-mono);
    font-size: var(--t-code);
    line-height: var(--t-code-lh);
    color: var(--ink);
    word-break: break-all;
  }

  .notice {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
    font-weight: 600;
  }
</style>
