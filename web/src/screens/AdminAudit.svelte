<script>
  import AdminShell from '../parts/AdminShell.svelte'
  import AuditLogPanel from '../parts/AuditLogPanel.svelte'
  import { api } from '../app/api.js'
  import { session } from '../app/session.svelte.js'
  import { states as t } from '../app/strings/audit.js'

  let spaces = $state([])

  async function loadSpaces() {
    if (!session.user?.is_site_admin) return
    const res = await api.get('/api/spaces')
    if (res.ok) spaces = res.data.spaces
  }

  loadSpaces()
</script>

<AdminShell current="audit">
  <div class="page">
    <h1 class="heading">{t.heading}</h1>
    <AuditLogPanel
      endpoint="/api/admin/audit"
      showSpace={true}
      {spaces}
      enabled={Boolean(session.user?.is_site_admin)}
    />
  </div>
</AdminShell>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  @media (min-width: 640px) {
    .heading {
      font-size: var(--t-title);
      line-height: var(--t-title-lh);
      letter-spacing: var(--t-title-ls);
    }
  }
</style>
