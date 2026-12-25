<script>
  import SearchSnippet from './SearchSnippet.svelte'
  import { comments as t } from '../app/strings/comments.js'

  // Comments that match the search, under the page results. Each links to its anchor on the page,
  // where the comment is highlighted (DESIGN 5.24). Loaded only when /api/search returns some.
  let { comments } = $props()

  const uid = $props.id()
  const href = (c) => `/s/${encodeURIComponent(c.space_key)}/p/${c.page_id}-${c.slug}#comment-${c.comment_id}`
</script>

<section class="hits" aria-labelledby={`hits-${uid}`}>
  <h2 id={`hits-${uid}`} class="heading">
    {t.hits.heading}
    <span class="count">{t.hits.count(comments.length)}</span>
  </h2>
  <ol class="list" aria-label={t.hits.list}>
    {#each comments as c (c.comment_id)}
      <li class="hit">
        <p class="title">
          <a class="link" href={href(c)}>{t.hits.on(c.page_title)}</a>
          <span class="key">{c.space_key}</span>
        </p>
        <p class="snippet"><SearchSnippet text={c.snippet.text} ranges={c.snippet.ranges} /></p>
      </li>
    {/each}
  </ol>
</section>

<style>
  .hits {
    display: flex;
    flex-direction: column;
    gap: var(--head-gap);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .count {
    margin-left: var(--s-2);
    font-size: var(--t-ui);
    font-weight: 400;
    color: var(--ink-muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .hit {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-3) 0;
    border-bottom: 1px solid var(--line);
  }

  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--s-2);
    margin: 0;
    font-size: var(--t-body);
    line-height: var(--t-body-lh);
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

  .key {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    font-weight: 400;
    color: var(--ink-muted);
  }

  .snippet {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
    overflow-wrap: anywhere;
  }
</style>
