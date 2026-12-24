<script>
  import AdminNav from '../../parts/AdminNav.svelte'
  import SecretReveal from '../../parts/SecretReveal.svelte'
  import CreateUserDialog from '../../parts/CreateUserDialog.svelte'
  import Button from '../../ui/Button.svelte'
  import { createUser as t, nav as navText } from '../../app/strings/admin.js'

  // Sample content for the Showcase only.
  const navItems = [{ id: 'users', label: navText.users, href: '/_showcase' }]

  let dialogOpen = $state(false)
  async function oncreate(username, displayName, isSiteAdmin, signInLink) {
    if (username === 'taken') {
      return {
        ok: false,
        status: 422,
        message: 'That username is already taken. Choose another.',
      }
    }
    return {
      ok: true,
      data: {
        user: {
          id: 99,
          username,
          display_name: displayName,
          is_site_admin: isSiteAdmin,
          status: 'active',
        },
        ...(signInLink
          ? { link: { url: 'https://wiki.example.com/welcome/sample', expires_at: 0 } }
          : { temporary_password: 'sample-temp-password-value' }),
      },
    }
  }
</script>

<section class="panel">
  <h2>Site admin</h2>
  <p class="note">Admin navigation shell, one-time temporary password reveal, and create user dialog. Sample content. Entering username "taken" demonstrates the duplicate error.</p>

  <div class="group">
    <h3>AdminNav</h3>
    <div class="nav-frame">
      <AdminNav items={navItems} current="users" label={navText.label} backHref="/" backLabel={navText.back} />
    </div>
  </div>

  <div class="group">
    <h3>SecretReveal</h3>
    <SecretReveal
      label={t.tempPasswordLabel}
      value="sample-temp-password-value"
      copyLabel={t.copyPassword}
      copiedLabel={t.copiedPassword}
      notice={t.tempPasswordNotice}
    />
  </div>

  <div class="group">
    <h3>CreateUserDialog</h3>
    <div>
      <Button variant="secondary" onclick={() => (dialogOpen = true)}>Create user</Button>
    </div>
    <CreateUserDialog bind:open={dialogOpen} {oncreate} />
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
    margin: 0;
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

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .nav-frame {
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    overflow: hidden;
  }
</style>
