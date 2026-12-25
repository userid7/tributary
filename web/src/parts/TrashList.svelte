<script>
  import Button from '../ui/Button.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import TicketKey from './TicketKey.svelte'
  import { relativeTime, exactTime } from '../app/time.js'
  import { trash as t } from '../app/strings/trash.js'

  let {
    pages = [],
    restoringId = null,
    purging = false,
    alert = undefined,
    onrestore = undefined,
    onpurge = undefined,
  } = $props()

  const columns = [
    { key: 'title', label: t.columns.title },
    { key: 'deleted_by', label: t.columns.deletedBy },
    { key: 'deleted_at', label: t.columns.deletedAt },
    { key: 'actions', label: t.columns.actions, actions: true },
  ]

  let busy = $derived(restoringId !== null || purging)
</script>

<div class="trash">
  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}

  <DataTable {columns} rows={pages} rowKey="id" label={t.tableLabel}>
    {#snippet cell(row, col)}
      {#if col.key === 'title'}
        <span class="title">{#if row.key}<TicketKey ticketKey={row.key} strong />{' '}{/if}{row.title}</span>
        {#if row.child_count > 0}
          <span class="muted">{t.childCount(row.child_count)}</span>
        {/if}
      {:else if col.key === 'deleted_by'}
        <span class={row.deleted_by ? 'who' : 'muted'}>{row.deleted_by || t.unknownUser}</span>
      {:else if col.key === 'deleted_at'}
        <time
          class="when"
          datetime={new Date(row.deleted_at * 1000).toISOString()}
          title={exactTime(row.deleted_at)}
        >
          {relativeTime(row.deleted_at)}
        </time>
      {:else}
        <div class="actions">
          <Button
            variant="secondary"
            size="mini"
            loading={restoringId === row.id}
            disabled={busy}
            onclick={() => onrestore?.(row)}
          >
            {restoringId === row.id ? t.restoring : t.restore}<span class="sr"> {row.title}</span>
          </Button>
          <Button
            variant="destructive"
            size="mini"
            disabled={busy}
            onclick={() => onpurge?.(row)}
          >
            {t.purge}<span class="sr"> {row.title}</span>
          </Button>
        </div>
      {/if}
    {/snippet}
  </DataTable>
</div>

<style>
  .trash {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .title {
    display: block;
    font-weight: 600;
  }

  .who {
    font-weight: 600;
  }

  .when {
    white-space: nowrap;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .muted {
    display: block;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--s-2);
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
