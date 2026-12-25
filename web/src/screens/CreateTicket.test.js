import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const now = Math.floor(Date.now() / 1000)
const statuses = [
  { id: 1, name: 'To do', category: 'todo', position: 0 },
  { id: 4, name: 'Done', category: 'done', position: 3 },
]
const created = { page: { id: 9, kind: 'ticket', space_key: 'eng', title: 'New', slug: 'new', html: '', role: 'editor', attachments: [] }, ticket: { key: 'ENG-54', number: 54, type: 'task', status: statuses[0], labels: [], subtasks: [], assignee: null, reporter: null, priority: 'medium' }, events: [] }

let posts

function open(path, { role = 'editor', post = () => json(201, created), tickets = [], epics = [], sprints = [], lookups = true, fields = [], fieldsOk = true } = {}) {
  session.status = 'in'
  session.user = me
  posts = []
  globalThis.fetch = vi.fn(async (url, init) => {
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled: true, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses })
    if (url === '/api/spaces/eng/tickets' && init?.method === 'POST') {
      posts.push(JSON.parse(init.body))
      return post()
    }
    if (url.startsWith('/api/spaces/eng/tickets?type=epic')) return lookups ? json(200, { tickets: epics, next_cursor: null }) : json(500, { code: 'storage', message: 'x' })
    if (url === '/api/spaces/eng/ticket-fields') return fieldsOk ? json(200, { fields }) : json(500, { code: 'storage', message: 'x' })
    if (url.startsWith('/api/spaces/eng/people?')) return json(200, { people: [{ username: 'sam', display_name: 'Sam Lee', can_see: true }] })
    if (url === '/api/spaces/eng/sprints') return lookups ? json(200, { sprints }) : json(500, { code: 'storage', message: 'x' })
    if (url.startsWith('/api/spaces/eng/tickets?')) return json(200, { tickets, next_cursor: null })
    if (url === '/api/spaces/eng/tickets/54') return json(200, created)
    if (url === '/api/spaces/eng/tickets/42')
      return json(200, { ...created, page: { ...created.page, id: 7, title: 'Parent ticket', slug: 'parent-ticket' }, ticket: { ...created.ticket, key: 'ENG-42', number: 42 } })
    if (url.endsWith('/versions')) return json(200, { versions: [], next_cursor: null })
    if (url.endsWith('/comments')) return json(200, { comments: [] })
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', path)
  route.path = path
  route.search = ''
  route.hash = ''
  return render(App)
}

// The description is the rich editor, loaded in its own chunk after the dialog opens.
const editorSurface = () =>
  waitFor(
    () => {
      const el = document.querySelector('.ProseMirror')
      if (!el?.editor) throw new Error('editor not mounted')
      return el
    },
    { timeout: 60000 },
  )

describe('Create ticket', { timeout: 90000 }, () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    document.body.innerHTML = ''
  })

  it('creates a ticket from the button and opens it', async () => {
    open('/s/eng/tickets')
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create ticket' })
    expect(dialog).toBeTruthy()
    // No pseudo-option: only the real statuses, the first To do one selected, and none sent (below).
    const status = within(dialog).getByLabelText('Status')
    expect([...status.options].map((o) => o.textContent.trim())).toEqual(['To do', 'Done'])
    expect(status.value).toBe('1')
    await fireEvent.input(screen.getByLabelText(/^Title/), { target: { value: ' Fix login ' } })
    const surface = await editorSurface()
    surface.editor.commands.setContent('Steps', { contentType: 'markdown' })
    await fireEvent.input(screen.getByLabelText('Labels'), { target: { value: 'auth, web' } })
    await fireEvent.input(screen.getByLabelText('Points'), { target: { value: '3' } })
    await fireEvent.click(screen.getByRole('radio', { name: 'Bug' }))
    await fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' }).at(-1))
    await waitFor(() => expect(posts).toHaveLength(1))
    expect(posts[0]).toEqual({ title: 'Fix login', type: 'bug', priority: 'medium', markdown: 'Steps', labels: ['auth', 'web'], points: 3 })
    await waitFor(() => expect(location.pathname).toBe('/s/eng/t/54'))
    await screen.findByText('Created ENG-54.')
    await screen.findByRole('heading', { level: 1, name: 'New' })
  })

  it('starts on the Title field and keeps Create in view', async () => {
    open('/s/eng/tickets')
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create ticket' })
    expect(dialog.parentElement.getAttribute('data-sheet')).toBe('true') // full screen under 800 px (DESIGN 7.1 P11)
    await waitFor(() => expect(document.activeElement).toBe(within(dialog).getByLabelText(/^Title/)))
    await editorSurface()
    expect(within(dialog).getByRole('textbox', { name: 'Description' })).toBeTruthy()
    expect(within(dialog).queryByLabelText('Description', { selector: 'textarea' })).toBeNull()
  })

  it('puts Cancel and Create in the dialog footer, outside the scrolling body, and says to create the ticket first to attach files', async () => {
    open('/s/eng/tickets')
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create ticket' })
    await editorSurface()
    const create = within(dialog).getByRole('button', { name: 'Create ticket' })
    expect(create.closest('.footer')).toBeTruthy()
    expect(create.closest('.body')).toBeNull()
    expect(create.getAttribute('form')).toBe(dialog.querySelector('form').id)
    expect(within(dialog).getByText('Create the ticket first to attach files.')).toBeTruthy()
    expect(within(dialog).queryByText(/Save the page first/)).toBeNull()
  })

  it('asks "Discard this ticket?" when closing with a title typed, and keeps the text on Keep editing', async () => {
    open('/s/eng/tickets')
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create ticket' })
    await fireEvent.input(within(dialog).getByLabelText(/^Title/), { target: { value: 'Half done' } })
    await fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(await within(dialog).findByText('Discard this ticket?')).toBeTruthy()
    expect(screen.getByRole('dialog', { name: 'Create ticket' })).toBeTruthy()
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Keep editing' }))
    expect(within(dialog).queryByText('Discard this ticket?')).toBeNull()
    expect(within(dialog).getByLabelText(/^Title/).value).toBe('Half done')
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await fireEvent.click(await within(dialog).findByRole('button', { name: 'Discard' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    await fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' })[0])
    expect((await screen.findByLabelText(/^Title/)).value).toBe('')
    expect(posts).toEqual([])
  })

  it('asks about a typed description too, and closes at once when nothing was typed', async () => {
    open('/s/eng/tickets')
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    let dialog = await screen.findByRole('dialog', { name: 'Create ticket' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    await fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' })[0])
    dialog = await screen.findByRole('dialog', { name: 'Create ticket' })
    ;(await editorSurface()).editor.commands.setContent('Only notes', { contentType: 'markdown' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
    expect(await within(dialog).findByText('Discard this ticket?')).toBeTruthy()
    expect(screen.getByRole('dialog', { name: 'Create ticket' })).toBeTruthy()
  })

  it('asks for a title and sends nothing', async () => {
    open('/s/eng/tickets')
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    await screen.findByRole('dialog')
    const buttons = screen.getAllByRole('button', { name: 'Create ticket' })
    await fireEvent.click(buttons.at(-1))
    await screen.findByText('Give the ticket a title.')
    expect(posts).toEqual([])
  })

  it('keeps what was typed and shows the server reason or the connection line when it fails', async () => {
    let n = 0
    open('/s/eng/tickets', { post: () => (++n === 1 ? json(422, { code: 'invalid', message: 'Tickets are turned off in this space.' }) : json(500, { code: 'storage', message: 'x' })) })
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    await fireEvent.input(await screen.findByLabelText(/^Title/), { target: { value: 'Keep me' } })
    const submit = () => fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' }).at(-1))
    await submit()
    expect((await screen.findByRole('alert')).textContent).toContain('Tickets are turned off in this space.')
    await submit()
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Your text is kept. Check your connection and try again.'))
    expect(screen.getByLabelText(/^Title/).value).toBe('Keep me')
    expect(location.pathname).toBe('/s/eng/tickets')
  })

  it('c opens the dialog, but not while typing, with a dialog open, or for a viewer', async () => {
    const a = open('/s/eng/tickets')
    await screen.findByLabelText('Label')
    const label = screen.getByLabelText('Label')
    label.focus()
    await fireEvent.keyDown(label, { key: 'c' })
    expect(screen.queryByRole('dialog')).toBeNull()
    label.blur()
    await fireEvent.keyDown(document.body, { key: 'c' })
    await screen.findByRole('dialog', { name: 'Create ticket' })
    a.unmount()
    document.body.innerHTML = ''
    open('/s/eng/tickets', { role: 'viewer' })
    await screen.findByLabelText('Label')
    await fireEvent.keyDown(document.body, { key: 'c' })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Create ticket' })).toBeNull()
  })

  it('Add sub-task opens it under the ticket with the parent key and a Sub-task type', async () => {
    open('/s/eng/t/42')
    await fireEvent.click(await screen.findByRole('button', { name: 'Add sub-task' }))
    await screen.findByRole('dialog', { name: 'Add a sub-task to ENG-42' })
    expect(screen.getByText('Parent: ENG-42 Parent ticket')).toBeTruthy()
    await fireEvent.input(screen.getByLabelText(/^Title/), { target: { value: 'Write tests' } })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' }).at(-1))
    await waitFor(() => expect(posts).toHaveLength(1))
    expect(posts[0]).toMatchObject({ title: 'Write tests', type: 'subtask', parent: 'ENG-42' })
  })

  it('sets an epic and a sprint, and leaves the epic out for an epic', async () => {
    const epics = [{ id: 205, key: 'ENG-5', title: 'Login rework', type: 'epic', status: statuses[0] }]
    const sprints = [{ id: 3, name: 'Sprint 14', state: 'active' }, { id: 2, name: 'Sprint 13', state: 'closed' }]
    open('/s/eng/tickets', { epics, sprints })
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    await fireEvent.input(await screen.findByLabelText(/^Title/), { target: { value: 'With epic' } })
    // The list behind the dialog has its own Epic filter, so look inside the dialog.
    const epic = await within(await screen.findByRole('dialog', { name: 'Create ticket' })).findByLabelText('Epic')
    await waitFor(() => expect(epic.disabled).toBe(false))
    expect([...screen.getByLabelText('Sprint').options].map((o) => o.textContent)).toEqual(['No sprint', 'Sprint 14'])
    await fireEvent.change(epic, { target: { value: 'ENG-5' } })
    await fireEvent.change(screen.getByLabelText('Sprint'), { target: { value: '3' } })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' }).at(-1))
    await waitFor(() => expect(posts).toHaveLength(1))
    expect(posts[0]).toMatchObject({ title: 'With epic', epic: 'ENG-5', sprint_id: 3 })
    await screen.findByRole('region', { name: 'Ticket fields' })
  })

  it('has no Epic field for an epic, and still creates when the lists cannot load', async () => {
    open('/s/eng/tickets', { lookups: false })
    await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
    await screen.findByText("Couldn't load the epics. You can still create the ticket.")
    expect(screen.getByText("Couldn't load the sprints. You can still create the ticket.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('radio', { name: 'Epic' }))
    expect(within(screen.getByRole('dialog', { name: 'Create ticket' })).queryByLabelText('Epic')).toBeNull()
    await fireEvent.input(screen.getByLabelText(/^Title/), { target: { value: 'An epic' } })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' }).at(-1))
    await waitFor(() => expect(posts).toHaveLength(1))
    expect(posts[0]).toMatchObject({ title: 'An epic', type: 'epic' })
    expect(posts[0].epic).toBeUndefined()
    await screen.findByRole('region', { name: 'Ticket fields' })
  })

  describe('custom fields', () => {
    const fields = [
      { id: 11, name: 'Environment', kind: 'select', options: ['dev', 'prod'], position: 0 },
      { id: 12, name: 'Estimate', kind: 'number', options: [], position: 1 },
      { id: 13, name: 'Customer', kind: 'text', options: [], position: 2 },
      { id: 14, name: 'Release date', kind: 'date', options: [], position: 3 },
      { id: 15, name: 'Reviewer', kind: 'user', options: [], position: 4 },
    ]
    const start = async (o) => {
      open('/s/eng/tickets', { fields, ...o })
      await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
      await fireEvent.input(await screen.findByLabelText(/^Title/), { target: { value: 'With fields' } })
      await fireEvent.click(await screen.findByText('More fields'))
    }
    const submit = () => fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' }).at(-1))

    it('sends every kind under More fields, keyed by the field id, and leaves the empty ones out', async () => {
      await start()
      await fireEvent.change(await within(await screen.findByRole('dialog')).findByLabelText('Environment'), { target: { value: 'prod' } })
      await fireEvent.input(screen.getByLabelText('Estimate'), { target: { value: '2.5' } })
      await fireEvent.input(screen.getByLabelText('Release date'), { target: { value: '2027-02-01' } })
      await fireEvent.input(screen.getByLabelText('Reviewer'), { target: { value: 'sa' } })
      await fireEvent.click(await screen.findByRole('option', { name: /Sam Lee/ }))
      expect(screen.getByText('Reviewer: @sam')).toBeTruthy()
      await submit()
      await waitFor(() => expect(posts).toHaveLength(1))
      expect(posts[0].fields).toEqual({ 11: 'prod', 12: 2.5, 14: '2027-02-01', 15: 'sam' })
      await screen.findByRole('region', { name: 'Ticket fields' })
    })

    it('Clear takes a chosen person back out', async () => {
      await start()
      await fireEvent.input(await screen.findByLabelText('Reviewer'), { target: { value: 'sa' } })
      await fireEvent.click(await screen.findByRole('option', { name: /Sam Lee/ }))
      await fireEvent.click(screen.getByRole('button', { name: 'Clear' }))
      await submit()
      await waitFor(() => expect(posts).toHaveLength(1))
      expect(posts[0].fields).toBeUndefined()
      await screen.findByRole('region', { name: 'Ticket fields' })
    })

    it('refuses a bad number or a long text before asking, under the field', async () => {
      await start()
      await fireEvent.input(await screen.findByLabelText('Estimate'), { target: { value: 'lots' } })
      await fireEvent.input(screen.getByLabelText('Customer'), { target: { value: 'x'.repeat(501) } })
      await submit()
      await screen.findByText('Enter a number, like 3 or 2.5.')
      expect(screen.getByText('Text is up to 500 characters.')).toBeTruthy()
      expect(posts).toEqual([])
    })

    it('has no More fields when the space has no custom fields, and says so when they cannot load', async () => {
      const a = open('/s/eng/tickets', { fields: [] })
      await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
      await screen.findByRole('dialog')
      await waitFor(() => expect(globalThis.fetch.mock.calls.some(([u]) => u === '/api/spaces/eng/ticket-fields')).toBe(true))
      expect(screen.queryByText('More fields')).toBeNull()
      a.unmount()
      document.body.innerHTML = ''
      open('/s/eng/tickets', { fieldsOk: false })
      await fireEvent.click(await screen.findByRole('button', { name: 'Create ticket' }))
      await screen.findByText("Couldn't load the custom fields. You can still create the ticket.")
    })
  })
})
