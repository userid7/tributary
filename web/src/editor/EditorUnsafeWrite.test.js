import { describe, it, expect, vi } from 'vitest'
import { render, screen, waitFor } from '@testing-library/svelte'
import { tick } from 'svelte'
import Host from './EditorUnsafeWrite.test.host.svelte'

// Review minor 1: a focused editor removed by a Svelte block fires blur, Tiptap dispatches a transaction inside
// the block, and the editor's state writes threw state_unsafe_mutation.
describe('Editor state writes during a Svelte block', () => {
  it('takes a transaction (cursor moved next to an @) inside a block without throwing', async () => {
    const mentions = { search: vi.fn(async () => ({ ok: true, people: [] })), spaceName: 'Engineering' }
    let surface
    let thrown
    const fire = () => {
      try {
        surface.editor.chain().focus('end').insertContent(' @c').run()
      } catch (e) {
        thrown = e
      }
      return true
    }
    const { component } = render(Host, { fire, mentions })
    surface = await waitFor(
      () => {
        const el = document.querySelector('.ProseMirror')
        if (!el) throw new Error('editor not mounted')
        return el
      },
      { timeout: 15000 },
    )
    component.start()
    await tick()
    expect(screen.getByText('fired')).toBeTruthy()
    expect(thrown).toBeUndefined()
  })
})
