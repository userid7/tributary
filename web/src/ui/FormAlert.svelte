<script>
  let { title, message } = $props()
</script>

<div class="alert" role="alert">
  <svg class="icon" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
    <path d="M8 1.5 15 14H1L8 1.5Z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" />
    <path d="M8 6v4M8 11.75v.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
  </svg>
  <p class="text"><strong class="title">{title}</strong> {message}</p>
</div>

<style>
  .alert {
    display: flex;
    gap: var(--s-2);
    align-items: flex-start;
    padding: var(--s-3);
    border-radius: var(--r-2);
    background: var(--del-bg);
    color: var(--del-ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .icon {
    flex: none;
    margin-top: var(--s-1);
  }

  .text {
    margin: 0;
  }

  .title {
    font-weight: 600;
  }
</style>
