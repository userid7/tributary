<script>
  import SearchSnippet from './SearchSnippet.svelte'
  import ActorLine from './ActorLine.svelte'
  import { session } from '../app/session.svelte.js'

  let { result, createdPrefix, editedPrefix } = $props()

  let href = $derived(`/s/${encodeURIComponent(result.space.key)}/p/${result.id}-${result.slug}`)
</script>

<article class="hit">
  <h2 class="title">
    <a class="link" {href}><SearchSnippet text={result.title} ranges={result.title_ranges} /></a>
  </h2>
  <p class="meta">
    <span>{result.space.name}</span>
    <span aria-hidden="true">·</span>
    <span class="key">{result.space.key}</span>
  </p>
  {#if result.snippet?.text}
    <p class="snippet"><SearchSnippet text={result.snippet.text} ranges={result.snippet.ranges} /></p>
  {/if}
  <ActorLine
    prefix={result.version === 1 ? createdPrefix : editedPrefix}
    name={result.updated_by}
    via={result.updated_via ?? undefined}
    isMe={Boolean(session.user?.display_name && result.updated_by === session.user.display_name)}
    version={result.version}
    at={result.updated_at}
  />
</article>

<style>
  .hit {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-4) 0;
    border-bottom: 1px solid var(--line);
  }

  .title {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .link {
    color: var(--action);
    text-decoration: none;
  }

  .link:hover {
    text-decoration: underline;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .key {
    font-family: var(--font-mono);
  }

  .snippet {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
    overflow-wrap: anywhere;
  }
</style>
