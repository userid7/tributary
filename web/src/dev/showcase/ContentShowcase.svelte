<script>
  import PageContent from '../../parts/PageContent.svelte'

  const sampleHtml = `
    <h1 id="release-checklist"><a id="^top"></a>Release checklist</h1>
    <p>
      Links: <a class="wikilink" href="/p/Deploy-guide">Deploy guide</a>,
      <a class="wikilink" href="/p/Deploy-guide#rollback">Deploy guide &gt; Rollback</a>,
      <a class="wikilink" href="/ops/On-call-rota">On-call rota</a>, and missing links
      <span class="wikilink wikilink-missing" data-title="Runbook draft">Runbook draft</span> (a link to New page for editors, see Page link picker) or
      <span class="wikilink wikilink-missing" data-title="Secret plan" data-space="sec">Secret plan</span>.
    </p>
    <p id="^para-1">
      This is <mark>highlighted</mark> text with <del>retired wording</del>, inline
      <code>trib serve</code>, inline math <span data-math-style="inline">E = mc^2</span>,
      and a footnote<sup class="footnote-ref"><a href="#fn-1" id="fnref-1" data-footnote-ref>1</a></sup>.
    </p>
    <p><span data-math-style="display">\\int_0^1 x\\,dx = \\frac{1}{2}</span></p>
    <blockquote>
      <p>Keep the previous binary alongside the release for 24 hours.</p>
    </blockquote>
    <div class="callout callout-note" data-callout="note">
      <div class="callout-title">Note</div>
      <div class="callout-content">
        <p>Run the backup before you deploy.</p>
      </div>
    </div>
    <details class="callout callout-tip" data-callout="tip" open>
      <summary class="callout-title">Open by default</summary>
      <div class="callout-content">
        <p>Use the staging key when verifying endpoints.</p>
      </div>
    </details>
    <div class="callout callout-important" data-callout="important">
      <div class="callout-title">Important</div>
      <div class="callout-content">
        <p>Check active database migrations before restarting.</p>
      </div>
    </div>
    <details class="callout callout-warning" data-callout="warning">
      <summary class="callout-title">Before you deploy</summary>
      <div class="callout-content">
        <p>Never restore over a live database.</p>
      </div>
    </details>
    <div class="callout callout-caution" data-callout="caution">
      <div class="callout-title">Caution</div>
      <div class="callout-content">
        <p>Purge removes all compressed page versions permanently.</p>
      </div>
    </div>
    <h2 id="steps">Steps</h2>
    <ol>
      <li>Tag the release</li>
      <li>Build the binary</li>
    </ol>
    <ul class="contains-task-list">
      <li class="task-list-item"><input type="checkbox" disabled="" checked="" /> Changelog written</li>
      <li class="task-list-item"><input type="checkbox" disabled="" /> Docs updated</li>
    </ul>
    <table>
      <thead>
        <tr>
          <th>Check</th>
          <th>Owner</th>
          <th>Status</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <td>Schema migration</td>
          <td>Platform</td>
          <td>Ready</td>
        </tr>
        <tr>
          <td>Rollback plan</td>
          <td>On-call</td>
          <td>Verified</td>
        </tr>
      </tbody>
    </table>
    <pre><code class="language-bash">trib backup ./backups/pre-release</code></pre>
    <h3 id="diagrams">Diagrams</h3>
    <pre><code class="language-mermaid">flowchart LR
  A[Edit] --&gt; B[Save]
  B --&gt; C[Render]</code></pre>
    <pre><code class="language-mermaid">flowchart LR
  A --&gt;</code></pre>
    <hr />
    <section class="footnotes" data-footnotes>
      <ol>
        <li id="fn-1">
          <p>The footnote text. <a href="#fnref-1" class="footnote-backref" data-footnote-backref data-footnote-backref-idx="1" aria-label="Back to reference 1">↩</a></p>
        </li>
      </ol>
    </section>
  `
</script>

<section class="panel">
  <h2>PageContent and MermaidBlock</h2>
  <p class="note">
    Server-rendered Markdown styled via content.css: all five callout looks and fold states, wiki links and missing links, highlights, footnotes, tables, task lists, code blocks with CopyButton, and valid plus invalid Mermaid blocks.
  </p>
  <div class="surface-wrap">
    <PageContent html={sampleHtml} />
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
