<script>
  import Button from '../ui/Button.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import Loading from '../ui/Loading.svelte'
  import Tag from '../ui/Tag.svelte'
  import { relativeTime, exactTime } from '../app/time.js'
  import { keys as t } from '../app/strings/apikeys.js'
  import { clientName } from '../app/strings/connect.js'

  // status: 'loading' | 'error' | 'ready'. `onrevoke(token)` runs after the inline confirm.
  let {
    status,
    tokens = [],
    alert = undefined,
    confirming = $bindable(undefined),
    revokingId = null,
    onconnect,
    onretry,
    onrevoke,
  } = $props()

  const columns = [
    { key: 'name', label: t.columns.name },
    { key: 'created', label: t.columns.created },
    { key: 'last_used', label: t.columns.lastUsed },
    { key: 'client', label: t.columns.client },
    { key: 'actions', label: t.columns.actions },
  ]
</script>

<section class="panel" aria-labelledby="api-keys-heading">
  <div class="top">
    <h2 id="api-keys-heading" class="heading">{t.heading}</h2>
    {#if status === 'ready' && tokens.length > 0}
      <Button variant="primary" onclick={onconnect}>{t.connect}</Button>
    {/if}
  </div>

  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: onretry }} />
  {:else if tokens.length === 0}
    <EmptyState
      title={t.emptyTitle}
      cause={t.empty}
      action={{ label: t.connect, variant: 'primary', onclick: onconnect }}
    />
  {:else}
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    <DataTable {columns} rows={tokens} rowKey="id" label={t.tableLabel} {confirming}>
      {#snippet cell(row, col)}
        {#if col.key === 'name'}
          <span class="name">{row.name}</span>
          <span class="via">{t.editsShow(row.name)}</span>
        {:else if col.key === 'created'}
          <time class="when" datetime={new Date(row.created_at * 1000).toISOString()} title={exactTime(row.created_at)}>
            {relativeTime(row.created_at)}
          </time>
        {:else if col.key === 'last_used'}
          {#if row.last_used_at}
            <time class="when" datetime={new Date(row.last_used_at * 1000).toISOString()} title={exactTime(row.last_used_at)}>
              {relativeTime(row.last_used_at)}
            </time>
          {:else}
            <span class="muted">{t.neverUsed}</span>
          {/if}
        {:else if col.key === 'client'}
          {#if row.client_last_seen}<Tag mono text={clientName(row.client_last_seen)} />{:else}<span class="muted">{t.noClient}</span>{/if}
        {:else}
          <div class="actions">
            <Button
              size="mini"
              loading={revokingId === row.id}
              disabled={revokingId !== null}
              onclick={() => (confirming = row.id)}
            >
              {revokingId === row.id ? t.revoking : t.revoke}<span class="sr"> {row.name}</span>
            </Button>
          </div>
        {/if}
      {/snippet}
      {#snippet confirmRow(row)}
        <InlineConfirm
          message={t.revokeConfirm(row.name)}
          confirmLabel={t.confirmRevoke}
          cancelLabel={t.cancel}
          onConfirm={() => {
            confirming = undefined
            onrevoke?.(row)
          }}
          onCancel={() => (confirming = undefined)}
        />
      {/snippet}
    </DataTable>
    <p class="note">{t.clientNote}</p>
  {/if}
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    margin-top: var(--s-5);
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .name {
    display: block;
    font-weight: 600;
  }

  .via {
    display: block;
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
    overflow-wrap: anywhere;
  }

  .when,
  .muted {
    font-size: var(--t-small);
    color: var(--ink-muted);
    white-space: nowrap;
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  @media (max-width: 639px) {
    .actions {
      justify-content: flex-start;
    }
  }
</style>
