<script>
  import SidebarLink from '../../parts/SidebarLink.svelte'
  import SidebarSpace from '../../parts/SidebarSpace.svelte'
</script>

<section class="panel">
  <h2>Sidebar rows</h2>
  <p class="note">
    SidebarSpace is the header of the sidebar and links to the space home. SidebarLink is one 30 px row: a 16 px icon,
    a label and an optional muted note; the current screen gets the selected look and <code>aria-current</code>.
    Sample content. Hover and Tab to see the other states.
  </p>

  <div class="grid">
    <div class="group">
      <h3>Space header</h3>
      <div class="frame">
        <SidebarSpace href="/_showcase" name="Engineering" line="Space · 42 pages" />
      </div>
    </div>

    <div class="group">
      <h3>Long name, one page, loading count</h3>
      <div class="frame">
        <SidebarSpace href="/_showcase" name="Platform reliability and incident response" line="Space · 1 page" />
        <SidebarSpace href="/_showcase" name="Docs" line="Space" />
      </div>
    </div>

    <div class="group">
      <h3>Ticket views: icons, the running sprint on Board, List current</h3>
      <div class="frame rows">
        <SidebarLink href="/_showcase" icon="board" label="Board" note="Sprint 14" />
        <SidebarLink href="/_showcase" icon="backlog" label="Backlog" />
        <SidebarLink href="/_showcase" icon="table" label="List" current />
        <SidebarLink href="/_showcase" icon="epics" label="Epics" />
        <SidebarLink href="/_showcase" icon="chart" label="Reports" />
      </div>
    </div>

    <div class="group">
      <h3>Rows: default, current, with a note, long label</h3>
      <div class="frame rows">
        <SidebarLink href="/_showcase" icon="clock" label="Recent changes" />
        <SidebarLink href="/_showcase" icon="trash" label="Trash" current />
        <SidebarLink href="/_showcase" icon="board" label="Board" note="Sprint 14" />
        <SidebarLink href="/_showcase" icon="sliders" label="Space settings and every other thing admins can change" />
      </div>
    </div>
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
  .note {
    margin: 0;
  }

  h3,
  .note {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(var(--sidebar-w), 1fr));
    gap: var(--s-4);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .frame {
    display: flex;
    flex-direction: column;
    padding: var(--s-2);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .rows {
    padding: var(--s-2);
  }
</style>
