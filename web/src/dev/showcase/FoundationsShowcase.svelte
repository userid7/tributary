<script>
  // The foundations (DESIGN 4, Channel palette): the wordmark, the type scale and the colour tokens, in the active theme.
  const swatches = [
    ['surface', 'Content, header, inputs'],
    ['chrome', 'Sidebar, columns'],
    ['sunken', 'Search, code, table header'],
    ['hover', 'Hover and open'],
    ['line', 'Dividers, stream lines'],
    ['line-strong', 'Input borders'],
    ['sel-bg', 'Selected row'],
    ['action', 'Links, primary, focus'],
    ['accent', 'Unread and mentions of you'],
    ['accent-tint', 'Mention chip'],
    ['add-bg', 'Insertions, TIP'],
    ['del-bg', 'Deletions, CAUTION'],
  ]
</script>

<section class="panel">
  <h2>Foundations (Channel)</h2>
  <p class="note">
    The logo is the word "Tributary" in Source Serif 4 600 and nowhere else uses the serif. Text is Public Sans, code
    and keys are Red Hat Mono. Switch the theme to check both sets of colours.
  </p>

  <div class="group">
    <h3>Wordmark: header, phone header, sign-in column</h3>
    <div class="row marks">
      <span class="wm wm-header">Tributary</span>
      <span class="wm wm-phone">Tributary</span>
      <span class="wm wm-auth">Tributary</span>
    </div>
  </div>

  <div class="group">
    <h3>Type scale</h3>
    <p class="t-title">Page title, Public Sans 700</p>
    <p class="t-h2">Heading 2, 700</p>
    <p class="t-h3">Heading 3, 700</p>
    <p class="t-body">Body text, 16 px on a 1.6 line. Reading width stays under 72 characters.</p>
    <p class="t-ui">UI text, 14 px. <strong>Emphasis is 600.</strong> <span class="muted">Metadata is muted.</span></p>
    <p class="t-small">Small text, 13 px: timestamps and helper text.</p>
    <p class="t-code">ENG-42 · v14 · trib_XXXXXXXXXXXX</p>
  </div>

  <div class="group">
    <h3>Colour tokens</h3>
    <ul class="swatches">
      {#each swatches as [name, use] (name)}
        <li class="swatch">
          <span class={`chip sw-${name}`} aria-hidden="true"></span>
          <span class="text"><code>--{name}</code><span class="use">{use}</span></span>
        </li>
      {/each}
    </ul>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  h2,
  h3,
  p {
    margin: 0;
  }

  h3,
  .note,
  .muted,
  .use {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .marks {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--s-5);
  }

  .wm {
    font-family: var(--font-wordmark);
    font-weight: 600;
    line-height: var(--t-wordmark-lh);
    letter-spacing: var(--t-wordmark-ls);
    color: var(--ink);
  }

  .wm-header {
    font-size: var(--t-wordmark);
  }

  .wm-phone {
    font-size: calc(var(--t-wordmark) * 0.81);
  }

  .wm-auth {
    font-size: calc(var(--t-wordmark) * 1.52);
  }

  .t-title {
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
  }

  .t-h2 {
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    font-weight: 700;
  }

  .t-h3 {
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 700;
  }

  .t-body {
    font-size: var(--t-body);
    line-height: var(--t-body-lh);
  }

  .t-ui {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .t-small {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }

  .t-code {
    font-family: var(--font-mono);
    font-size: var(--t-code);
    line-height: var(--t-code-lh);
  }

  .swatches {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: var(--s-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .swatch {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .chip {
    flex-shrink: 0;
    width: var(--field-h-lg);
    height: var(--btn-h);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  code {
    font-size: var(--t-small);
  }

  .sw-surface { background: var(--surface); }
  .sw-chrome { background: var(--chrome); }
  .sw-sunken { background: var(--sunken); }
  .sw-hover { background: var(--hover); }
  .sw-line { background: var(--line); }
  .sw-line-strong { background: var(--line-strong); }
  .sw-sel-bg { background: var(--sel-bg); }
  .sw-action { background: var(--action); }
  .sw-accent { background: var(--accent); }
  .sw-accent-tint { background: var(--accent-tint); }
  .sw-add-bg { background: var(--add-bg); }
  .sw-del-bg { background: var(--del-bg); }
</style>
