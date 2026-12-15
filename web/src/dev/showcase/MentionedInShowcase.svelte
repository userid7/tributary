<script>
  import MentionedIn from '../../parts/MentionedIn.svelte'
  import RightRail from '../../parts/RightRail.svelte'
  import { rail as t } from '../../app/strings/rail.js'
  import { pushToast } from '../../ui/toast.svelte.js'

  const sampleBacklinks = [
    { id: 12, space_key: 'eng', title: 'Production runbook', slug: 'production-runbook' },
  ]

  const sampleMentions = [
    { id: 18, space_key: 'eng', title: 'Release checklist', slug: 'release-checklist' },
    { id: 27, space_key: 'ops', title: 'On-call rota', slug: 'on-call-rota' },
  ]

  let interactiveMentions = $state(sampleMentions.slice())
  let interactiveBusy = $state(null)

  function handleInteractiveLink(page) {
    interactiveBusy = page.id
    setTimeout(() => {
      interactiveMentions = interactiveMentions.filter((m) => m.id !== page.id)
      interactiveBusy = null
      pushToast({ message: t.linkedToast(page.title) })
    }, 300)
  }
</script>

<section class="panel">
  <h2>Mentioned in (DESIGN 5.13, 6)</h2>
  <p class="note">
    Unlinked mentions under Linked from in the 224 px right rail. Hidden when empty; editors see a ghost Link it button per row.
  </p>

  <div class="grid">
    <div class="rail-box">
      <h3>None (hidden when empty)</h3>
      <div class="rail-frame">
        <RightRail
          headings={[{ level: 2, text: 'Overview', id: 'overview' }]}
          linkedFrom={sampleBacklinks}
          mentionedIn={[]}
          currentSpaceKey="eng"
          canEdit={true}
        />
      </div>
    </div>

    <div class="rail-box">
      <h3>Some (editor, interactive Link it)</h3>
      <div class="rail-frame">
        <MentionedIn
          pages={interactiveMentions}
          currentSpaceKey="eng"
          label={t.mentionedIn}
          countLabel={t.mentionedCount}
          canLink={true}
          linkLabel={t.linkIt}
          linkingLabel={t.linking}
          busyId={interactiveBusy}
          onlink={handleInteractiveLink}
        />
      </div>
    </div>

    <div class="rail-box">
      <h3>Link it busy</h3>
      <div class="rail-frame">
        <MentionedIn
          pages={sampleMentions}
          currentSpaceKey="eng"
          label={t.mentionedIn}
          countLabel={t.mentionedCount}
          canLink={true}
          linkLabel={t.linkIt}
          linkingLabel={t.linking}
          busyId={18}
        />
      </div>
    </div>

    <div class="rail-box">
      <h3>Error</h3>
      <div class="rail-frame">
        <MentionedIn
          pages={sampleMentions}
          currentSpaceKey="eng"
          label={t.mentionedIn}
          countLabel={t.mentionedCount}
          canLink={true}
          linkLabel={t.linkIt}
          linkingLabel={t.linking}
          errorTitle={t.linkErrorTitle}
          error={t.linkError}
        />
      </div>
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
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

  h3 {
    margin: 0 0 var(--s-2);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--s-4);
    align-items: start;
  }

  .rail-frame {
    width: var(--rail-w);
    max-width: 100%;
    padding: var(--s-4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }
</style>
