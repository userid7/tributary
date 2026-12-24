<script>
  import { exportSpace as t } from '../app/strings/settings.js'

  // The download is a plain link: the browser sends the session cookie and saves the zip as it streams.
  // `download` makes the router leave the click alone. Not a Button: that component takes no `download`,
  // and a change to it would grow every screen that imports it (Epics has no room).
  let { spaceKey } = $props()
</script>

<section class="export" aria-labelledby="export-space-heading">
  <h2 id="export-space-heading" class="heading">{t.heading}</h2>
  <p class="note">{t.note}</p>
  <div class="actions">
    <a class="download" href={`/api/spaces/${encodeURIComponent(spaceKey)}/export.zip`} download>{t.action}</a>
  </div>
</section>

<style>
  .export {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    max-width: var(--content-max);
    margin-top: var(--s-4);
    padding-top: var(--s-5);
    border-top: 1px solid var(--line);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .actions {
    display: flex;
  }

  /* The secondary Button, as a link. */
  .download {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--btn-h);
    padding: 0 var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--surface);
    color: var(--ink);
    font-family: var(--font-sans);
    font-size: var(--t-ui);
    line-height: 1;
    font-weight: 600;
    text-decoration: none;
    white-space: nowrap;
    transition:
      background-color var(--motion-fast),
      border-color var(--motion-fast),
      color var(--motion-fast);
  }

  .download:hover {
    background: var(--hover);
  }

  .download:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (pointer: coarse) {
    .download {
      min-height: var(--touch-target);
    }
  }
</style>
