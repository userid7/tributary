<script>
  import SearchResults from '../../parts/SearchResults.svelte'
  import Header from '../../parts/Header.svelte'
  import HeaderSearch from '../../parts/HeaderSearch.svelte'
  import { session } from '../../app/session.svelte.js'
  import { bar } from '../../app/strings/bar.js'

  // Sample data, not real people.
  const now = Math.floor(Date.now() / 1000)
  const sampleSpaces = [
    { key: 'eng', name: 'Engineering' },
    { key: 'ops', name: 'Operations' },
  ]
  const sampleResults = [
    {
      id: 12,
      slug: 'deploy-guide',
      title: 'Deploy guide',
      title_ranges: [{ start: 0, end: 6 }],
      space: { key: 'eng', name: 'Engineering' },
      snippet: {
        text: 'Run the deploy checklist before promoting a release to production.',
        ranges: [{ start: 8, end: 14 }],
      },
      version: 4,
      updated_by: 'Alex (sample)',
      updated_via: 'Claude Code',
      updated_at: now - 3600,
    },
    {
      id: 19,
      slug: 'rollback-steps',
      title: 'Rollback steps',
      title_ranges: [],
      space: { key: 'ops', name: 'Operations' },
      snippet: {
        text: '…if a deploy fails health checks, run the previous tag…',
        ranges: [{ start: 6, end: 12 }],
      },
      version: 1,
      updated_by: 'Blake (sample)',
      updated_via: null,
      updated_at: now - 86400,
    },
  ]

  session.search = HeaderSearch
  let noop = () => {}
</script>

<section class="panel">
  <h2>Search</h2>
  <p class="note">
    Header search bar and the search results view (DESIGN 5.2, 5.22, 6): empty, loading, results with mark highlights, no match, spelling corrected, partial match, and error. Sample content.
  </p>

  <div class="group">
    <h3>Header with search box</h3>
    <Header
      name="Alex (sample)"
      profileHref="/_showcase"
      onlogout={noop}
      logoutLabel={bar.logout}
      ontheme={noop}
      themeLabel="Theme (sample)"
    />
  </div>

  <div class="group">
    <h3>Empty (before typing)</h3>
    <SearchResults status="idle" query="" spaces={sampleSpaces} onspacechange={noop} />
  </div>

  <div class="group">
    <h3>Loading</h3>
    <SearchResults status="loading" query="deploy" spaces={sampleSpaces} loadingDelay={0} onspacechange={noop} />
  </div>

  <div class="group">
    <h3>Results (title matches first, highlighted ranges)</h3>
    <SearchResults
      status="ready"
      query="deploy"
      spaces={sampleSpaces}
      results={sampleResults}
      onspacechange={noop}
    />
  </div>

  <div class="group">
    <h3>Spelling corrected (link searches the original words)</h3>
    <SearchResults
      status="ready"
      query="deploymnet"
      spaces={sampleSpaces}
      results={sampleResults}
      correctedQuery="deployment"
      originalQuery="deploymnet"
      onspacechange={noop}
      onsearchoriginal={noop}
    />
  </div>

  <div class="group">
    <h3>Partial match (no page has every word)</h3>
    <SearchResults
      status="ready"
      query="what to do when the deploy fails"
      spaces={sampleSpaces}
      results={sampleResults}
      partial
      onspacechange={noop}
    />
  </div>

  <div class="group">
    <h3>No match (with space filter)</h3>
    <SearchResults
      status="ready"
      query="unicorn"
      space="eng"
      spaces={sampleSpaces}
      results={[]}
      onspacechange={noop}
      onclearspace={noop}
    />
  </div>

  <div class="group">
    <h3>Error (query preserved, retry action)</h3>
    <SearchResults
      status="error"
      query="deploy"
      spaces={sampleSpaces}
      onspacechange={noop}
      onretry={noop}
    />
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
  h3 {
    margin: 0;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
</style>
