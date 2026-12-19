import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import MentionWarning from './MentionWarning.svelte'

const ayu = { username: 'ayu', display_name: 'Ayu Pratiwi' }
const dewi = { username: 'dewi', display_name: 'Dewi Lestari' }

describe('MentionWarning', () => {
  it('says who will not be told, in the wording for a comment, an edit in progress and a finished save', () => {
    const a = render(MentionWarning, { props: { people: [ayu], spaceName: 'Engineering', context: 'comment' } })
    expect(screen.getByText('Not everyone will be told')).toBeTruthy()
    expect(screen.getByText("@ayu can't see Engineering, so Ayu Pratiwi won't get a notification. Ask a space admin to add them, or post without them.")).toBeTruthy()
    a.unmount()
    const b = render(MentionWarning, { props: { people: [ayu], spaceName: 'Engineering', context: 'save' } })
    expect(screen.getByText("@ayu can't see Engineering, so Ayu Pratiwi won't get a notification when you save. Ask a space admin to add them, or save without them.")).toBeTruthy()
    b.unmount()
    render(MentionWarning, { props: { people: [ayu, dewi], spaceName: 'Engineering', context: 'save', done: true } })
    expect(screen.getByText("@ayu and @dewi can't see Engineering, so Ayu Pratiwi and Dewi Lestari didn't get a notification. Ask a space admin to add them.")).toBeTruthy()
  })
})
