<script>
  import Button from '../ui/Button.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { relativeTime, exactTime } from '../app/time.js'
  import { deletedSpaces as t } from '../app/strings/spaceTrash.js'

  let {
    spaces = [],
    restoringKey = null,
    alert = undefined,
    onrestore = undefined,
  } = $props()

  const columns = [
    { key: 'space', label: t.columns.space },
    { key: 'deleted_by', label: t.columns.deletedBy },
    { key: 'deleted_at', label: t.columns.deletedAt },
    { key: 'actions', label: t.columns.actions, actions: true },
  ]

  let busy = $derived(restoringKey !== null)
</script>

<div class="list">
  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}

  <DataTable {columns} rows={spaces} rowKey="key" label={t.tableLabel}>
    {#snippet cell(row, col)}
      {#if col.key === 'space'}
        <span class="title">{row.name}</span>
        <span class="meta">
          <span class="mono">{row.key}</span>
          <span class="sep" aria-hidden="true">/</span>
          <span>{t.pageCount(row.page_count ?? 0)}</span>
        </span>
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
            loading={restoringKey === row.key}
            disabled={busy}
            onclick={() => onrestore?.(row)}
          >
            {restoringKey === row.key ? t.restoring : t.restore}<span class="sr"> {row.name}</span>
          </Button>
        </div>
      {/if}
    {/snippet}
  </DataTable>
</div>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .title {
    display: block;
    font-weight: 600;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .sep {
    color: var(--line-strong);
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
