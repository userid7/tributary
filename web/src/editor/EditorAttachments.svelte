<script>
  import Button from '../ui/Button.svelte'
  import { fileName, uploaderName, fileExtension, formatSize } from '../app/attachments.js'
  import { attachments as t } from '../app/strings/attachments.js'

  // The page's files under the editor, each with Insert in page (DESIGN 5.24, "Attachments in the
  // editor"). Presentational: `oninsert(file)` runs the editor command. `agentMarker` is the key
  // mark slot, filled when the parallel key mark lands.
  let { files = [], ticket = false, oninsert = undefined, agentMarker = undefined } = $props()
</script>

<section class="attached" aria-labelledby="editor-attachments-head">
  <h2 id="editor-attachments-head" class="heading">{t.heading}</h2>
  {#if files.length > 0}
    <ul class="list">
      {#each files as file (file.id)}
        {@const name = fileName(file)}
        {@const uploader = uploaderName(file)}
        <li class="row">
          <span class="ext-tile" aria-hidden="true">{fileExtension(name)}</span>
          <div class="info">
            <span class="name">{name}</span>
            <span class="meta">
              <span class="size">{formatSize(file.size)}</span>
              {#if uploader}
                <span aria-hidden="true">·</span>
                <span>{uploader}{#if file.via && agentMarker}{@render agentMarker(file)}{/if}</span>
              {/if}
            </span>
          </div>
          <Button variant="ghost" size="mini" onclick={() => oninsert?.(file)}>
            <span aria-hidden="true">{t.insertInPage}</span><span class="sr">{t.insertInPageFor(name)}</span>
          </Button>
        </li>
      {/each}
    </ul>
    <p class="hint">{t.insertHint}</p>
  {/if}
  <p class="hint">{ticket ? t.persistTicketHint : t.persistHint}</p>
</section>

<style>
  .attached {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-top: var(--s-4);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
    color: var(--ink);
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
    flex-shrink: 0;
    background: var(--sunken);
    color: var(--ink-muted);
    font-family: var(--font-mono);
    font-size: var(--t-small);
    font-weight: 600;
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
    gap: var(--s-2);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .size {
    font-family: var(--font-mono);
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
</style>
