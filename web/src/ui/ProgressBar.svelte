<script>
  let {
    label,
    value = 0,
    text = undefined,
  } = $props()

  let clamped = $derived(Math.min(100, Math.max(0, Math.round(Number(value) || 0))))
</script>

<div class="progress-wrap">
  <progress
    class="bar"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={clamped}
    value={clamped}
    max={100}
  ></progress>
  {#if text}
    <p class="text">{text}</p>
  {/if}
</div>

<style>
  .progress-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    width: 100%;
  }

  .bar {
    display: block;
    width: 100%;
    height: var(--s-1);
    border: 0;
    border-radius: var(--r-1);
    background: var(--line);
    color: var(--action);
    appearance: none;
    overflow: hidden;
  }

  .bar::-webkit-progress-bar {
    background: var(--line);
    border-radius: var(--r-1);
  }

  .bar::-webkit-progress-value {
    background: var(--action);
    border-radius: var(--r-1);
  }

  .bar::-moz-progress-bar {
    background: var(--action);
    border-radius: var(--r-1);
  }

  .text {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
