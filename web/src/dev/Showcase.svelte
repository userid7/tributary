<script>
  import { theme, toggleTheme } from '../app/theme.svelte.js'
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import AuthLayout from '../parts/AuthLayout.svelte'
  import Header from '../parts/Header.svelte'
  import { login as loginText } from '../app/strings/login.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import InteractionShowcase from './showcase/InteractionShowcase.svelte'
  import FormsShowcase from './showcase/FormsShowcase.svelte'
  import ContentShowcase from './showcase/ContentShowcase.svelte'
  import SpacesShowcase from './showcase/SpacesShowcase.svelte'
  import AccountShowcase from './showcase/AccountShowcase.svelte'
  import HeaderMenuShowcase from './showcase/HeaderMenuShowcase.svelte'
  import LogoutDraftsShowcase from './showcase/LogoutDraftsShowcase.svelte'
  import PrimitivesShowcase from './showcase/PrimitivesShowcase.svelte'
  import AdminShowcase from './showcase/AdminShowcase.svelte'
  import SpaceSettingsShowcase from './showcase/SpaceSettingsShowcase.svelte'
  import ExportSpaceShowcase from './showcase/ExportSpaceShowcase.svelte'
  import GroupsShowcase from './showcase/GroupsShowcase.svelte'
  import AuditShowcase from './showcase/AuditShowcase.svelte'
  import PagesShowcase from './showcase/PagesShowcase.svelte'
  import PageTreeShowcase from './showcase/PageTreeShowcase.svelte'
  import EditorShowcase from './showcase/EditorShowcase.svelte'
  import DiffShowcase from './showcase/DiffShowcase.svelte'
  import RestoreShowcase from './showcase/RestoreShowcase.svelte'
  import ReportsShowcase from './showcase/ReportsShowcase.svelte'

  import WritingShowcase from './showcase/WritingShowcase.svelte'
  import MoveShowcase from './showcase/MoveShowcase.svelte'
  import RecentShowcase from './showcase/RecentShowcase.svelte'
  import TidyT4Showcase from './showcase/TidyT4Showcase.svelte'
  import SpaceRecentShowcase from './showcase/SpaceRecentShowcase.svelte'
  import TicketsHeadShowcase from './showcase/TicketsHeadShowcase.svelte'
  import TidyTicketsShowcase from './showcase/TidyTicketsShowcase.svelte'
  import MobileShowcase from './showcase/MobileShowcase.svelte'
  import ObsidianShowcase from './showcase/ObsidianShowcase.svelte'
  import MermaidEditorShowcase from './showcase/MermaidEditorShowcase.svelte'
  import SearchShowcase from './showcase/SearchShowcase.svelte'
  import SearchLinkingShowcase from './showcase/SearchLinkingShowcase.svelte'
  import TicketRowsShowcase from './showcase/TicketRowsShowcase.svelte'
  import TicketLinksShowcase from './showcase/TicketLinksShowcase.svelte'
  import TicketBulkShowcase from './showcase/TicketBulkShowcase.svelte'
  import ToastStatesShowcase from './showcase/ToastStatesShowcase.svelte'
  import SavedFiltersShowcase from './showcase/SavedFiltersShowcase.svelte'
  import HistoryShowcase from './showcase/HistoryShowcase.svelte'
  import TrashShowcase from './showcase/TrashShowcase.svelte'
  import SpaceTrashShowcase from './showcase/SpaceTrashShowcase.svelte'
  import TicketTrashShowcase from './showcase/TicketTrashShowcase.svelte'
  import TicketTidyShowcase from './showcase/TicketTidyShowcase.svelte'
  import RailShowcase from './showcase/RailShowcase.svelte'
  import ApiKeysShowcase from './showcase/ApiKeysShowcase.svelte'
  import ConnectAgentShowcase from './showcase/ConnectAgentShowcase.svelte'
  import MentionedInShowcase from './showcase/MentionedInShowcase.svelte'
  import QuickSwitcherShowcase from './showcase/QuickSwitcherShowcase.svelte'
  import AgentMarkerShowcase from './showcase/AgentMarkerShowcase.svelte'
  import WatchShowcase from './showcase/WatchShowcase.svelte'
  import QuickCreateShowcase from './showcase/QuickCreateShowcase.svelte'
  import InboxShowcase from './showcase/InboxShowcase.svelte'
  import WatchedPagesShowcase from './showcase/WatchedPagesShowcase.svelte'
  import AttachmentsShowcase from './showcase/AttachmentsShowcase.svelte'
  import EditorAttachmentsShowcase from './showcase/EditorAttachmentsShowcase.svelte'
  import CommentsShowcase from './showcase/CommentsShowcase.svelte'
  import MentionsShowcase from './showcase/MentionsShowcase.svelte'
  import PeopleShowcase from './showcase/PeopleShowcase.svelte'
  import SignInLinkShowcase from './showcase/SignInLinkShowcase.svelte'
  import PageLinkShowcase from './showcase/PageLinkShowcase.svelte'
  import FoundationsShowcase from './showcase/FoundationsShowcase.svelte'
  import SidebarShowcase from './showcase/SidebarShowcase.svelte'
  import TicketsShowcase from './showcase/TicketsShowcase.svelte'
  import TicketFieldsShowcase from './showcase/TicketFieldsShowcase.svelte'
  import BoardShowcase from './showcase/BoardShowcase.svelte'
  import BoardScreenShowcase from './showcase/BoardScreenShowcase.svelte'
  import BacklogShowcase from './showcase/BacklogShowcase.svelte'
  import SprintReportShowcase from './showcase/SprintReportShowcase.svelte'
  import DraftsShowcase from './showcase/DraftsShowcase.svelte'

  let textValue = $state('')
  let slugValue = $state('Eng')
  let dialogOpen = $state(false)
  let dialogPageTitle = $state('')
</script>

<main class="showcase">
  <header class="topbar">
    <div>
      <h1>Tributary UI Showcase</h1>
      <p class="subtitle">
        Theme: <strong>{theme.current}</strong>. Hover with a pointer and Tab for keyboard focus (2 px action outline).
      </p>
    </div>
    <Button variant="secondary" onclick={toggleTheme}>
      Switch to {theme.current === 'dark' ? 'light' : 'dark'} theme
    </Button>
  </header>

  <section class="panel">
    <h2>Button</h2>
    <p class="note">
      Variants: primary, secondary, ghost, destructive. Sizes: default (32 px) and mini (28 px).
      Interactive states include hover, focus, active, disabled, loading, and link rendering via href.
    </p>

    <div class="group">
      <h3>Variants (default size)</h3>
      <div class="row">
        <Button variant="primary">Save page</Button>
        <Button variant="secondary">Post comment</Button>
        <Button variant="ghost">History</Button>
        <Button variant="destructive">Move to trash</Button>
      </div>
    </div>

    <div class="group">
      <h3>Mini size (28 px)</h3>
      <div class="row">
        <Button variant="primary" size="mini">Save</Button>
        <Button variant="secondary" size="mini">Cancel</Button>
        <Button variant="ghost" size="mini">Copy</Button>
        <Button variant="destructive" size="mini">Remove</Button>
      </div>
    </div>

    <div class="group">
      <h3>Disabled and loading</h3>
      <div class="row">
        <Button variant="primary" disabled>Save page</Button>
        <Button variant="secondary" disabled>Post comment</Button>
        <Button variant="ghost" disabled>History</Button>
        <Button variant="destructive" disabled>Move to trash</Button>
        <Button variant="primary" loading>Saving...</Button>
        <Button variant="secondary" loading>Posting...</Button>
      </div>
    </div>

    <div class="group">
      <h3>Link buttons (href)</h3>
      <div class="row">
        <Button variant="secondary" href="/_showcase">Link button</Button>
        <Button variant="ghost" size="mini" href="/_showcase">Mini link</Button>
        <Button variant="secondary" href="/_showcase" disabled>Disabled link</Button>
      </div>
    </div>
  </section>

  <section class="panel">
    <h2>Input</h2>
    <p class="note">
      Labels are always visible above fields. Hover, focus, hint, error (linked with aria-describedby), and disabled states.
    </p>
    <div class="grid">
      <Input
        label="Space name"
        placeholder="Engineering"
        bind:value={textValue}
      />
      <Input
        label="Email address"
        type="email"
        placeholder="you@company.com"
        hint="Used for notifications and login."
      />
      <Input
        label="Space slug"
        bind:value={slugValue}
        hint="Shown in URLs."
        error="Use 2 to 32 lowercase letters, numbers or dashes."
      />
      <Input
        label="Read-only slug"
        value="architecture"
        disabled
      />
    </div>
  </section>

  <section class="panel">
    <h2>Dialog</h2>
    <p class="note">
      Traps Tab focus inside the modal, closes on Escape, and returns focus to the trigger button.
    </p>
    <div class="row">
      <Button variant="secondary" onclick={() => (dialogOpen = true)}>Open dialog</Button>
    </div>

    <Dialog bind:open={dialogOpen} title="Create page">
      <Input
        label="Page title"
        placeholder="Deployment guide"
        bind:value={dialogPageTitle}
        hint="You can rename the page later."
      />
      {#snippet footer()}
        <Button variant="secondary" onclick={() => (dialogOpen = false)}>Cancel</Button>
        <Button
          variant="primary"
          onclick={() => {
            dialogOpen = false
            pushToast({ message: `Created "${dialogPageTitle || 'Untitled page'}".` })
            dialogPageTitle = ''
          }}
        >
          Create page
        </Button>
      {/snippet}
    </Dialog>
  </section>

  <InteractionShowcase />

  <section class="panel">
    <h2>Toast and ToastHost</h2>
    <p class="note">
      Bottom-centre confirmation messages that remain until Dismiss is clicked.
    </p>
    <div class="row">
      <Button
        variant="secondary"
        onclick={() => pushToast({ message: 'Link copied.' })}
      >
        Push plain toast
      </Button>
      <Button
        variant="secondary"
        onclick={() =>
          pushToast({
            message: 'Saved as v15. 2 watchers were notified.',
            action: {
              label: 'View version',
              onclick: () => pushToast({ message: 'Opened v15.' }),
            },
          })}
      >
        Push toast with action
      </Button>
    </div>
  </section>

  <FormsShowcase />
  <ContentShowcase />
  <SpacesShowcase />
  <AccountShowcase />
  <HeaderMenuShowcase />
  <LogoutDraftsShowcase />
  <PrimitivesShowcase />
  <AdminShowcase />
  <SpaceSettingsShowcase />
  <ExportSpaceShowcase />
  <GroupsShowcase />
  <AuditShowcase />
  <PagesShowcase />
  <PageTreeShowcase />
  <EditorShowcase />
  <DiffShowcase />
  <RestoreShowcase />
  <ReportsShowcase />

  <WritingShowcase />
  <MoveShowcase />
  <RecentShowcase />
  <TidyT4Showcase />
  <SpaceRecentShowcase />
  <TicketsHeadShowcase />
  <TidyTicketsShowcase />
  <MobileShowcase />
  <ObsidianShowcase />
  <MermaidEditorShowcase />
  <SearchShowcase />
  <SearchLinkingShowcase />
  <TicketRowsShowcase />
  <TicketLinksShowcase />
  <TicketBulkShowcase />
  <ToastStatesShowcase />
  <SavedFiltersShowcase />
  <HistoryShowcase />
  <TrashShowcase />
  <SpaceTrashShowcase />
  <TicketTrashShowcase />
  <TicketTidyShowcase />
  <RailShowcase />
  <ApiKeysShowcase />
  <ConnectAgentShowcase />
  <MentionedInShowcase />
  <QuickSwitcherShowcase />
  <AgentMarkerShowcase />
  <WatchShowcase />
  <QuickCreateShowcase />
  <InboxShowcase />
  <WatchedPagesShowcase />
  <AttachmentsShowcase />
  <EditorAttachmentsShowcase />
  <CommentsShowcase />
  <MentionsShowcase />
  <PeopleShowcase />
  <SignInLinkShowcase />
  <PageLinkShowcase />
  <FoundationsShowcase />
  <SidebarShowcase />
  <TicketsShowcase />
  <TicketFieldsShowcase />
  <BoardShowcase />
  <BoardScreenShowcase />
  <BacklogShowcase />
  <SprintReportShowcase />
  <DraftsShowcase />
  <section class="panel">
    <h2>FormAlert</h2>
    <p class="note">The form-level failure that blocks the whole form (DESIGN.md 5.10): CAUTION look, title word, one sentence naming the next step.</p>
    <div class="grid">
      <FormAlert title={loginText.badCredentialsTitle} message={loginText.badCredentials} />
      <FormAlert title={loginText.lockedTitle} message={loginText.locked('14:32')} />
      <FormAlert title={loginText.deactivatedTitle} message={loginText.deactivated} />
      <FormAlert title={loginText.networkTitle} message={loginText.network} />
    </div>
  </section>

  <section class="panel">
    <h2>Header (app bar)</h2>
    <Header name="Sample User" onlogout={() => pushToast({ message: 'Log out clicked.' })} />
    <Header />
  </section>

  <section class="panel">
    <h2>AuthLayout and the Login states</h2>
    <p class="note">Option A, column (DESIGN.md 5.14). Large field and large full-width button are 44 px. Left to right: empty, field errors, server error, busy.</p>
    <div class="grid">
      <AuthLayout title={loginText.heading} tagline={loginText.tagline} help={loginText.help}>
        <Input large label={loginText.username} />
        <Input large label={loginText.password} type="password" />
        <Button variant="primary" size="large" block>{loginText.submit}</Button>
      </AuthLayout>
      <AuthLayout title={loginText.heading} help={loginText.help}>
        <Input large label={loginText.username} error={loginText.usernameMissing} />
        <Input large label={loginText.password} type="password" error={loginText.passwordMissing} />
        <Button variant="primary" size="large" block>{loginText.submit}</Button>
      </AuthLayout>
      <AuthLayout title={loginText.heading} help={loginText.help}>
        <FormAlert title={loginText.lockedTitle} message={loginText.locked('14:32')} />
        <Input large label={loginText.username} value="alice" />
        <Input large label={loginText.password} type="password" />
        <Button variant="primary" size="large" block>{loginText.submit}</Button>
      </AuthLayout>
      <AuthLayout title={loginText.heading} help={loginText.help}>
        <Input large label={loginText.username} value="alice" />
        <Input large label={loginText.password} type="password" />
        <Button variant="primary" size="large" block loading>{loginText.busy}</Button>
      </AuthLayout>
    </div>
  </section>
</main>

<style>
  .showcase {
    max-width: var(--content-max);
    margin: 0 auto;
    padding: var(--s-6) var(--s-4) var(--s-8);
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
  }

  .topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s-4);
    padding-bottom: var(--s-4);
    border-bottom: 1px solid var(--line);
  }

  h1 {
    margin: 0;
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
  }

  .subtitle {
    margin: var(--s-1) 0 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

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

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--s-4);
  }
</style>
