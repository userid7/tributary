import { describe, it, expect, beforeEach } from 'vitest'
import { render } from '@testing-library/svelte'
import PageContent from './PageContent.svelte'
import { session } from '../app/session.svelte.js'

const html =
  '<p><span class="mention" data-username="alice">@alice</span> and <span class="mention" data-username="bob">@bob</span></p>'

describe('PageContent mentions', () => {
  beforeEach(() => document.body.replaceChildren())

  it('gives the accent chip class to a mention of the signed-in user and to nobody else', () => {
    session.user = { id: 1, username: 'alice', display_name: 'Alice' }
    const { container } = render(PageContent, { props: { html } })
    expect([...container.querySelectorAll('.mention')].map((e) => e.classList.contains('mention-you'))).toEqual([true, false])
  })

  it('leaves the server HTML alone for someone who is not mentioned', () => {
    session.user = { id: 3, username: 'carol', display_name: 'Carol' }
    const { container } = render(PageContent, { props: { html } })
    expect(container.querySelector('.mention-you')).toBeNull()
  })
})
