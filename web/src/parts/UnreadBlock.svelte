<script>
  import NotificationItem from './NotificationItem.svelte'
  import Button from '../ui/Button.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { unreadBlock as t } from '../app/strings/inbox.js'

  // Home's "Unread for you" block (DESIGN 5.24). `status`: 'loading' | 'error' | 'ready'. Ready with nothing
  // unread renders nothing, so Home only shows it when it has something to say.
  let { status = 'loading', items = [], count = 0, inboxHref = '/inbox', onretry = undefined, onopen = undefined } = $props()
</script>

{#if status !== 'ready' || items.length > 0}
  <section class="block" aria-labelledby="unread-heading">
    <div class="top">
      <h2 id="unread-heading" class="heading">
        {t.heading}
        {#if status === 'ready'}<span class="count">{count}</span>{/if}
      </h2>
      <Button variant="ghost" href={inboxHref}>{t.open}</Button>
    </div>
    {#if status === 'loading'}
      <Loading variant="rows" rows={2} label={t.loading} />
    {:else if status === 'error'}
      <ErrorState cause={t.error} action={{ label: t.retry, onclick: onretry }} />
    {:else}
      <ul class="list">
        {#each items as n (n.id)}
          <li><NotificationItem {n} compact {onopen} /></li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin-bottom: var(--s-5);
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    min-height: var(--btn-h);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .count {
    font-size: var(--t-ui);
    font-weight: 400;
    color: var(--ink-muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--line);
    border-bottom: 0;
    border-radius: var(--r-2);
    overflow: hidden;
  }
</style>
