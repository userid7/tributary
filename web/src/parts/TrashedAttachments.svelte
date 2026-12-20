<script>
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Loading from '../ui/Loading.svelte'
  import { relativeTime, exactTime } from '../app/time.js'
  import { fileName, uploaderName, fileExtension, formatSize } from '../app/attachments.js'
  import { attachments as t } from '../app/strings/attachments.js'

  let {
    status = 'loading',
    files = [],
    restoring = null,
    restoreError = '',
    agentMarker = undefined,
    onrestore = undefined,
    onretry = undefined,
  } = $props()
</script>

<div class="trashed" aria-label={t.trashedLabel}>
  {#if status === 'loading'}
    <Loading label={t.loadingTrashed} />
  {:else if status === 'error'}
    <ErrorState
      title={t.trashedLoadErrorTitle}
      cause={t.trashedLoadError}
      action={{ label: t.trashedLoadRetry, onclick: onretry }}
    />
  {:else if files.length === 0}
    <EmptyState cause={t.emptyTrashed} />
  {:else}
    {#if restoreError}
      <FormAlert title={t.restoreErrorTitle} message={restoreError} />
    {/if}
    <ul class="list" aria-label={t.trashedLabel}>
      {#each files as file (file.id)}
        {@const name = fileName(file)}
        {@const uploader = uploaderName(file)}
        <li class="row">
          <span class="ext-tile" aria-hidden="true">{fileExtension(name)}</span>
          <div class="info">
            <span class="name">{name}</span>
            <div class="meta">
              <span class="size">{formatSize(file.size)}</span>
              {#if uploader}
                <span aria-hidden="true">·</span>
                <span class="uploader">
                  {uploader}{#if file.via && agentMarker}{@render agentMarker(file)}{/if}
                </span>
              {/if}
              {#if file.deleted_at}
                <span aria-hidden="true">·</span>
                <time datetime={new Date(file.deleted_at * 1000).toISOString()} title={exactTime(file.deleted_at)}>
                  {t.movedToTrashAt(relativeTime(file.deleted_at))}
                </time>
              {/if}
            </div>
          </div>
          <div class="actions">
            <Button
              variant="ghost"
              size="mini"
              loading={restoring === file.id}
              disabled={restoring !== null}
              onclick={() => onrestore?.(file.id)}
            >
              {restoring === file.id ? t.restoring : t.restore}<span class="sr"> {name}</span>
            </Button>
          </div>
        </li>
      {/each}
    </ul>
    <p class="hint">{t.trashedHint}</p>
  {/if}
</div>

<style>
  .trashed {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
    overflow: hidden;
  }

  .list > li + li {
    border-top: 1px solid var(--line);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-3);
  }

  .ext-tile {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: calc(var(--s-5) + var(--s-4));
    height: calc(var(--s-5) + var(--s-4));
    border-radius: var(--r-1);
    background: var(--sunken);
    color: var(--ink-muted);
    font-family: var(--font-mono);
    font-size: var(--t-small);
    font-weight: 600;
    flex-shrink: 0;
  }

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .name {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .size {
    font-family: var(--font-mono);
  }

  .uploader {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
  }

  .actions {
    display: flex;
    align-items: center;
    flex-shrink: 0;
  }

  .hint {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  @media (max-width: 639px) {
    .row {
      flex-wrap: wrap;
      align-items: flex-start;
    }

    .actions {
      width: 100%;
      justify-content: flex-start;
      padding-left: calc(var(--s-5) + var(--s-4) + var(--s-3));
    }
  }
</style>
