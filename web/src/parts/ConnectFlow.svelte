<script>
  import { onDestroy } from 'svelte'
  import AgentScope from './AgentScope.svelte'
  import ConnectionCheck from './ConnectionCheck.svelte'
  import SecretReveal from './SecretReveal.svelte'
  import Button from '../ui/Button.svelte'
  import ChoiceGroup from '../ui/ChoiceGroup.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Input from '../ui/Input.svelte'
  import Tabs from '../ui/Tabs.svelte'
  import { api } from '../app/api.js'
  import { clients, promptFor, connect as t } from '../app/strings/connect.js'

  // The four steps. `create(name)` and `list()` default to the API; the Showcase passes fakes.
  // `base` is this server's address; the page is served from it, so the browser's origin is the same address.
  let {
    person = 'You',
    base = location.origin,
    create = (name) => api.post('/api/me/tokens', { name }),
    list = () => api.get('/api/me/tokens'),
    pollMs = 5000,
    slowMs = 120000,
  } = $props()

  const options = clients.map((c) => ({ value: c.id, label: c.name }))
  let agentId = $state(clients[0].id)
  let agent = $derived(clients.find((c) => c.id === agentId))
  let name = $state(clients[0].name)
  let nameError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let created = $state(null) // { token, secret }
  let tab = $state('setup')

  // Step 4. `state` is waiting, slow, connected or revoked; `failed` is set while the last poll failed.
  let check = $state('waiting')
  let seen = $state(undefined)
  let failed = $state(false)

  const pick = (id) => (name = clients.find((c) => c.id === id).name)

  async function submit(event) {
    event.preventDefault()
    if (busy || created) return
    alert = undefined
    const trimmed = name.trim()
    nameError = !trimmed ? t.nameMissing : trimmed.length > 60 ? t.nameLong : undefined
    if (nameError) return
    busy = true
    const res = await create(trimmed)
    busy = false
    if (res.ok) {
      created = res.data
      tab = 'setup'
    } else if (res.status === 422) {
      nameError = res.message
    } else {
      alert = { title: t.failTitle, message: t.fail }
    }
  }

  function restart() {
    created = null
    check = 'waiting'
    failed = false
    seen = undefined
  }

  // Poll while a key is waiting for its first call. The effect's cleanup also runs when the page is left.
  $effect(() => {
    if (!created || check === 'connected' || check === 'revoked') return
    const id = created.token.id
    const slow = setTimeout(() => {
      if (check === 'waiting') check = 'slow'
    }, slowMs)
    const timer = setInterval(async () => {
      const res = await list()
      if (!res.ok) {
        failed = true
        return
      }
      failed = false
      const row = res.data.tokens.find((x) => x.id === id)
      if (!row) check = 'revoked'
      else if (row.last_used_at) {
        seen = row.client_last_seen
        check = 'connected'
      }
    }, pollMs)
    return () => {
      clearTimeout(slow)
      clearInterval(timer)
    }
  })

  let url = $derived(base.replace(/\/$/, ''))
</script>

<div class="flow">
  <AgentScope />

  <ol class="steps">
    <li class="step" data-done={created ? 'true' : undefined}>
      <span class="num" aria-hidden="true">1</span>
      <div class="body">
        <ChoiceGroup label={t.agentLabel} {options} bind:value={agentId} disabled={Boolean(created)} onchange={pick} />
      </div>
    </li>

    <li class="step" data-done={created ? 'true' : undefined}>
      <span class="num" aria-hidden="true">2</span>
      <div class="body">
        {#if created}
          <SecretReveal
            label={t.secretLabel}
            value={created.secret}
            copyLabel={t.copyKey}
            copiedLabel={t.keyCopied}
            notice={t.notice}
          />
          <p class="note">{t.shownAs(person, created.token.name)}</p>
        {:else}
          <form class="form" onsubmit={submit} novalidate>
            {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
            <Input label={t.name} name="key-name" autocomplete="off" hint={t.hint(person)} bind:value={name} error={nameError} />
            <div><Button type="submit" variant="primary" loading={busy}>{busy ? t.creating : t.create}</Button></div>
          </form>
        {/if}
      </div>
    </li>

    {#if created}
      <li class="step" data-done={check === 'connected' ? 'true' : undefined}>
        <span class="num" aria-hidden="true">3</span>
        <div class="body">
          <Tabs
            mode="panels"
            label={t.tabsLabel}
            items={[
              { id: 'setup', label: t.tabSetup },
              { id: 'prompt', label: t.tabPrompt },
            ]}
            bind:current={tab}
          >
            {#snippet panel(id)}
              {#if id === 'setup'}
                {#if agent.note}<p class="note">{agent.note}</p>{/if}
                {#each agent.snippets(url, created.secret) as snippet (snippet.label)}
                  {@render block(snippet.label, snippet.text)}
                {/each}
              {:else if agent.bridge}
                <p class="note">{t.noPromptNote(agent.name)}</p>
                <Button onclick={() => (tab = 'setup')}>{t.showConfig}</Button>
              {:else}
                {@render block(t.promptIntro, promptFor(url, created.secret))}
              {/if}
            {/snippet}
          </Tabs>
        </div>
      </li>

      <li class="step" data-done={check === 'connected' ? 'true' : undefined}>
        <span class="num" aria-hidden="true">4</span>
        <div class="body">
          <ConnectionCheck state={check} keyName={created.token.name} client={seen} {failed} onrestart={restart} />
        </div>
      </li>
    {/if}
  </ol>
</div>

{#snippet block(label, text)}
  <div class="block">
    <p class="label">{label}</p>
    <pre class="code">{text}</pre>
    <div class="copy">
      <CopyButton {text} label={t.copy} copiedLabel={t.copied} variant="primary" />
      <span class="note">{t.notice}</span>
    </div>
  </div>
{/snippet}

<style>
  .flow {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .step {
    display: flex;
    gap: var(--s-3);
    padding: var(--s-4) 0;
    border-top: 1px solid var(--line);
  }

  .num {
    flex: none;
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    font-family: var(--font-mono);
    font-size: var(--t-small);
  }

  .step[data-done='true'] .num {
    background: var(--sel-bg);
    border-color: var(--action);
    color: var(--action);
  }

  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .form,
  .block {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin-bottom: var(--s-3);
  }

  .label,
  .note {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .code {
    margin: 0;
    padding: var(--s-3);
    background: var(--sunken);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    font-family: var(--font-mono);
    font-size: var(--t-code);
    line-height: var(--t-code-lh);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .copy {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-3);
  }

  .copy .note {
    font-weight: 600;
  }
</style>
