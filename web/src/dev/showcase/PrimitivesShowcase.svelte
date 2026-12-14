<script>
  import Icon from '../../ui/Icon.svelte'
  import IconButton from '../../ui/IconButton.svelte'
  import SearchField from '../../ui/SearchField.svelte'
  import Kbd from '../../ui/Kbd.svelte'
  import Tag from '../../ui/Tag.svelte'
  import Avatar from '../../ui/Avatar.svelte'
  import AvatarStack from '../../ui/AvatarStack.svelte'
  import Toolbar from '../../ui/Toolbar.svelte'
  import ToolbarButton from '../../ui/ToolbarButton.svelte'
  import Tree from '../../ui/Tree.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'

  const iconNames = [
    'search',
    'bell',
    'eye',
    'eye-off',
    'comment',
    'paperclip',
    'clock',
    'chevron',
    'plus',
    'pencil',
    'trash',
    'gear',
    'sun',
    'moon',
    'more',
    'check',
    'close',
    'copy',
  ]
  const iconSizes = [12, 14, 16, 18]

  let watching = $state(false)
  let menuExpanded = $state(false)

  let searchQuery = $state('')
  let submittedQuery = $state('')

  let bold = $state(true)
  let italic = $state(false)
  let code = $state(false)

  const treeItems = [
    {
      id: 'overview',
      label: 'Engineering handbook',
      href: '#overview',
    },
    {
      id: 'guides',
      label: 'Guides',
      href: '#guides',
      children: [
        {
          id: 'setup',
          label: 'Local setup',
          href: '#setup',
          children: [
            {
              id: 'windows',
              label: 'Windows notes',
              href: '#windows',
            },
          ],
        },
        {
          id: 'deploy',
          label: 'Deployment checklist',
          href: '#deploy',
        },
      ],
    },
    {
      id: 'changelog',
      label: 'Release notes',
      href: '#changelog',
    },
  ]
  let selectedPage = $state('setup')
  let expandedPages = $state(['guides'])

  const watcherNames = [
    'Hanan Abiyyi',
    'Rina Putri',
    'Dewi Lestari',
    'Budi Santoso',
    'Siti Aminah',
  ]
</script>

<section class="panel">
  <h2>Icon</h2>
  <p class="note">
    All 18 inline SVG icons on a 16 px grid, 1.5 px stroke, square caps, mitred joins, shown at 12, 14, 16, and 18 px.
  </p>
  <div class="icon-grid">
    {#each iconNames as name (name)}
      <div class="icon-card">
        <div class="icon-sizes">
          {#each iconSizes as size (size)}
            <span class="icon-sample" title={`${name} (${size} px)`}>
              <Icon {name} {size} />
            </span>
          {/each}
        </div>
        <span class="icon-name">{name}</span>
      </div>
    {/each}
  </div>
</section>

<section class="panel">
  <h2>IconButton</h2>
  <p class="note">
    34 px square ghost buttons (44 px on touch) with required label (aria-label and title), pressed, expanded, and disabled states.
  </p>
  <div class="row">
    <IconButton icon="bell" label="Notifications" onclick={() => pushToast({ message: 'Opened notifications.' })} />
    <IconButton
      icon={watching ? 'eye' : 'eye-off'}
      label={watching ? 'Stop watching' : 'Watch page'}
      pressed={watching}
      onclick={() => (watching = !watching)}
    />
    <IconButton icon="eye" label="Pressed state" pressed={true} />
    <IconButton
      icon="more"
      label="More actions"
      expanded={menuExpanded}
      onclick={() => (menuExpanded = !menuExpanded)}
    />
    <IconButton icon="more" label="Expanded state" expanded={true} />
    <IconButton icon="trash" label="Delete page" disabled />
  </div>
</section>

<section class="panel">
  <h2>SearchField, Kbd and Tag</h2>
  <p class="note">
    SearchField has a visually hidden label, Kbd shortcut hint, Enter submit, and Escape clear. Tag supports sans and mono variants.
  </p>
  <div class="grid">
    <div class="group">
      <h3>Default (Enter submits, Escape clears)</h3>
      <SearchField
        label="Search pages"
        placeholder="Search pages"
        bind:value={searchQuery}
        onsubmit={(q) => (submittedQuery = q)}
      />
      {#if submittedQuery}
        <p class="note">Submitted: {submittedQuery}</p>
      {/if}
    </div>
    <div class="group">
      <h3>Custom shortcut</h3>
      <SearchField label="Quick switcher" placeholder="Jump to page" shortcut="Ctrl+K" />
    </div>
    <div class="group">
      <h3>No shortcut and disabled</h3>
      <SearchField label="Filter users" placeholder="Filter by name" shortcut="" />
      <SearchField label="Disabled search" value="deployment" disabled />
    </div>
  </div>
  <div class="group">
    <h3>Kbd and Tag</h3>
    <div class="row">
      <Kbd text="/" />
      <Kbd text="Ctrl+K" />
      <Kbd text="Enter" />
      <Kbd text="Esc" />
      <Tag text="draft" />
      <Tag text="via Claude Code" mono />
      <Tag text="v14" mono />
      <Tag text="group" mono />
    </div>
  </div>
</section>

<section class="panel">
  <h2>Avatar and AvatarStack</h2>
  <p class="note">
    Initials from the first two words at 24 px or 30 px on --sunken. AvatarStack caps visible avatars with +N and an accessible list of names.
  </p>
  <div class="row">
    <Avatar name="Hanan Abiyyi" size={24} />
    <Avatar name="Rina Putri Lestari" size={24} />
    <Avatar name="Alice" size={24} />
    <Avatar name="" size={24} />
    <Avatar name="Hanan Abiyyi" size={30} />
    <Avatar name="Dewi Lestari" size={30} />
    <Avatar name="Alice" size={30} />
  </div>
  <div class="row">
    <AvatarStack names={watcherNames.slice(0, 3)} max={4} size={24} label="Page watchers" />
    <AvatarStack names={watcherNames} max={3} size={24} label="All watchers" />
    <AvatarStack names={watcherNames} max={3} size={30} label="Large watchers stack" />
  </div>
</section>

<section class="panel">
  <h2>Toolbar and ToolbarButton</h2>
  <p class="note">
    role="toolbar" with roving tabindex, Left/Right (or Up/Down when vertical), Home, End, 30 px buttons, and pressed state (--sel-bg / --action).
  </p>
  <div class="row">
    <Toolbar label="Editor formatting">
      <ToolbarButton label="Heading 2" pressed={false} onclick={() => pushToast({ message: 'Heading 2.' })}>
        H2
      </ToolbarButton>
      <ToolbarButton label="Bold" icon="pencil" pressed={bold} onclick={() => (bold = !bold)} />
      <ToolbarButton label="Italic" pressed={italic} onclick={() => (italic = !italic)}>I</ToolbarButton>
      <ToolbarButton label="Inline code" pressed={code} onclick={() => (code = !code)}>Code</ToolbarButton>
      <ToolbarButton label="Attach file" icon="paperclip" onclick={() => pushToast({ message: 'Attach file.' })} />
      <ToolbarButton label="Comment" icon="comment" disabled />
    </Toolbar>
    <Toolbar label="View controls" orientation="vertical">
      <ToolbarButton label="Add item" icon="plus" />
      <ToolbarButton label="Settings" icon="gear" pressed={true} />
    </Toolbar>
  </div>
</section>

<section class="panel">
  <h2>Tree and TreeItem</h2>
  <p class="note">
    ARIA tree pattern with one tab stop, arrow keys (Up/Down/Right/Left), Home, End, Enter to select, 30 px rows, and stream lines.
  </p>
  <div class="tree-box">
    <Tree
      label="Space pages"
      items={treeItems}
      bind:selected={selectedPage}
      bind:expanded={expandedPages}
      onselect={(item) => pushToast({ message: `Selected "${item.label}".` })}
    />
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

  .icon-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: var(--s-2);
  }

  .icon-card {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-2);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-1);
  }

  .icon-sizes {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    color: var(--ink);
  }

  .icon-sample {
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .icon-name {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .tree-box {
    max-width: var(--sidebar-w);
    padding: var(--s-2);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }
</style>
