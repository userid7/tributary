<script>
  import { onMount } from 'svelte'
  import PageContent from '../../parts/PageContent.svelte'
  import { toolbar as t } from '../../app/strings/editor.js'

  // What the server renders for Obsidian syntax (src/domain/markdown/render.rs): every callout
  // type, custom titles, folded and open callouts, highlights, hidden comments, math and footnotes.
  const sampleHtml = `
    <div class="callout callout-note" data-callout="note">
      <div class="callout-title">Note</div>
      <div class="callout-content"><p>Callout type note, look note.</p></div>
    </div>
    <div class="callout callout-note" data-callout="info">
      <div class="callout-title">Info</div>
      <div class="callout-content"><p>Callout type info, look note.</p></div>
    </div>
    <div class="callout callout-note" data-callout="todo">
      <div class="callout-title">Todo</div>
      <div class="callout-content"><p>Callout type todo, look note.</p></div>
    </div>
    <div class="callout callout-note" data-callout="abstract">
      <div class="callout-title">Abstract</div>
      <div class="callout-content"><p>Callout type abstract, look note.</p></div>
    </div>
    <div class="callout callout-note" data-callout="quote">
      <div class="callout-title">Quote</div>
      <div class="callout-content"><p>Callout type quote, look note.</p></div>
    </div>
    <div class="callout callout-tip" data-callout="tip">
      <div class="callout-title">Tip</div>
      <div class="callout-content"><p>Callout type tip, look tip.</p></div>
    </div>
    <div class="callout callout-tip" data-callout="success">
      <div class="callout-title">Success</div>
      <div class="callout-content"><p>Callout type success, look tip.</p></div>
    </div>
    <div class="callout callout-tip" data-callout="example">
      <div class="callout-title">Example</div>
      <div class="callout-content"><p>Callout type example, look tip.</p></div>
    </div>
    <div class="callout callout-important" data-callout="question">
      <div class="callout-title">Question</div>
      <div class="callout-content"><p>Callout type question, look important.</p></div>
    </div>
    <div class="callout callout-important" data-callout="important">
      <div class="callout-title">Important</div>
      <div class="callout-content"><p>Callout type important, look important.</p></div>
    </div>
    <div class="callout callout-warning" data-callout="warning">
      <div class="callout-title">Warning</div>
      <div class="callout-content"><p>Callout type warning, look warning.</p></div>
    </div>
    <div class="callout callout-caution" data-callout="danger">
      <div class="callout-title">Danger</div>
      <div class="callout-content"><p>Callout type danger, look caution.</p></div>
    </div>
    <div class="callout callout-caution" data-callout="failure">
      <div class="callout-title">Failure</div>
      <div class="callout-content"><p>Callout type failure, look caution.</p></div>
    </div>
    <div class="callout callout-caution" data-callout="bug">
      <div class="callout-title">Bug</div>
      <div class="callout-content"><p>Callout type bug, look caution.</p></div>
    </div>
    <div class="callout callout-caution" data-callout="caution">
      <div class="callout-title">Caution</div>
      <div class="callout-content"><p>Callout type caution, look caution.</p></div>
    </div>
    <div class="callout callout-note" data-callout="note">
      <div class="callout-title">Note</div>
      <div class="callout-content"><p>Unknown types read as notes.</p></div>
    </div>
    <div class="callout callout-tip" data-callout="tip">
      <div class="callout-title">A custom title replaces the type word</div>
      <div class="callout-content"><p>Custom title, not foldable.</p></div>
    </div>
    <details class="callout callout-warning" data-callout="warning">
      <summary class="callout-title">Folded: closed until opened</summary>
      <div class="callout-content"><p>Written as <code>&gt; [!warning]- Folded</code>.</p></div>
    </details>
    <details class="callout callout-tip" data-callout="tip" open>
      <summary class="callout-title">Folded: open by default</summary>
      <div class="callout-content"><p>Written as <code>&gt; [!tip]+ Open</code>.</p></div>
    </details>
    <p id="^para-1">
      Text with <mark>a highlight</mark>, a hidden comment (nothing shown between these words),
      inline math <span data-math-style="inline">E = mc^2</span> and a footnote<sup class="footnote-ref"><a href="#fn-1" id="fnref-1" data-footnote-ref>1</a></sup>.
    </p>
    <p><span data-math-style="display">\\int_0^1 x\\,dx = \\frac{1}{2}</span></p>
    <section class="footnotes" data-footnotes>
      <ol>
        <li id="fn-1">
          <p>The footnote text. <a href="#fnref-1" class="footnote-backref" data-footnote-backref aria-label="Back to reference 1">↩</a></p>
        </li>
      </ol>
    </section>
  `

  // The same syntax in the real editor: callouts, highlights, wiki links and footnotes pass through.
  const sample = [
    '> [!warning]- Folded in the page, always open here', '> Edit the body; the marker and title stay.', '',
    'A ==highlight==, a [[Deploy guide|link]], math $E = mc^2$ and a note.[^1]', '', '[^1]: The footnote text.', '',
  ].join('\n')
  let Editor = $state(null)
  onMount(() => import('../../editor/Editor.svelte').then((m) => (Editor = m.default)))
</script>

<section class="panel">
  <h2>Obsidian syntax</h2>
  <p class="note">
    Page view (server render) of callouts of every type, custom titles, folded and open callouts, highlights, comments, math and footnotes, then the same syntax in the editor.
  </p>
  <div class="surface-wrap">
    <PageContent html={sampleHtml} />
  </div>
  <div class="surface-wrap">
    {#if Editor}
      <Editor markdown={sample} labels={t} />
    {/if}
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .surface-wrap {
    padding: var(--s-5);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }
</style>
