<script>
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { view as t } from '../app/strings/ticketScreen.js'

  // The sub-tasks of a ticket (SPEC 17.8): a row each, and Add sub-task for editors.
  let { subtasks, spaceKey, canAdd = false, onadd = undefined } = $props()
</script>

<section class="subtasks" aria-labelledby="subtasks-heading">
  <div class="head">
    <h2 id="subtasks-heading" class="heading">{t.subtasks}</h2>
    {#if subtasks.length === 0}<span class="empty">{t.none}</span>{/if}
    {#if canAdd}<span class="add"><Button size="mini" variant="ghost" onclick={onadd}><Icon name="plus" size={12} />{t.addSubtask}</Button></span>{/if}
  </div>
  {#if subtasks.length > 0}
    <ul class="list">
      {#each subtasks as s (s.id)}
        <li class="row">
          <TicketTypeIcon type={s.type} />
          <TicketKey ticketKey={s.key} href={ticketPath(spaceKey, s.key.split('-').pop())} resolved={s.status.category === 'done'} />
          <a class="title" href={ticketPath(spaceKey, s.key.split('-').pop())}>{s.title}</a>
          <StatusLozenge name={s.status.name} category={s.status.category} />
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .subtasks {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--s-6);
  }

  .add {
    margin-left: auto;
  }

  .heading {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .empty {
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    font-size: var(--t-ui);
  }

  .row + .row {
    border-top: 1px solid var(--line);
  }

  .title {
    flex: 1;
    min-width: 0;
    color: var(--ink);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .title:hover {
    color: var(--action);
    text-decoration: underline;
  }
</style>
