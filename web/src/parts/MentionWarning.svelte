<script>
  import { comments as t } from '../app/strings/comments.js'

  // The IMPORTANT look (DESIGN 5.7): why a mention will not reach someone. `people` holds
  // { username, display_name }. `done` is the wording after the save, when it is already so.
  let { people, spaceName, context = 'comment', done = false } = $props()
</script>

<div class="warning" role="status">
  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter" aria-hidden="true">
    <path d="M14 8 A6 6 0 1 1 2 8 A6 6 0 1 1 14 8 Z" />
    <path d="M8 4.5 V8.5" />
    <path d="M8 10.5 V11" />
  </svg>
  <div class="copy">
    <p class="title">{t.warning.title}</p>
    <p class="text">{t.warning.text(people, spaceName, context, done)}</p>
  </div>
</div>

<style>
  .warning {
    display: flex;
    gap: var(--s-2);
    padding: var(--s-3);
    background: var(--sunken);
    color: var(--ink);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
  }

  svg {
    flex-shrink: 0;
    margin-top: var(--s-0);
  }

  .copy {
    min-width: 0;
  }

  .title {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
  }

  .text {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    overflow-wrap: anywhere;
  }
</style>
