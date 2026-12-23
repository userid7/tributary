import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import PageContent from './PageContent.svelte'
// PageContent imports MermaidBlock and CopyButton lazily; preloading it keeps the dynamic import to a microtask.
import './MermaidBlock.svelte'
import '../ui/CopyButton.svelte'

async function settle() {
  for (let i = 0; i < 5; i++) {
    await vi.advanceTimersByTimeAsync(0)
    await tick()
  }
}

const mockInitialize = vi.fn()
const mockRender = vi.fn()
const factorySpy = vi.fn()

vi.mock('mermaid', () => {
  factorySpy()
  return {
    default: {
      initialize: mockInitialize,
      render: mockRender,
    },
  }
})

describe('PageContent', () => {
  let writeText

  beforeEach(() => {
    vi.useFakeTimers()
    mockInitialize.mockReset()
    mockRender.mockReset()
    mockRender.mockResolvedValue({
      svg: '<svg data-testid="rendered-mermaid"><text>A to B</text></svg>',
    })
    writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', {
      clipboard: { writeText },
    })
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('does not import mermaid when the page has no diagram', async () => {
    const html = '<p>Plain text</p><pre><code class="language-rust">fn main() {}</code></pre>'
    render(PageContent, { html })
    await settle()

    expect(factorySpy).not.toHaveBeenCalled()
    expect(mockInitialize).not.toHaveBeenCalled()
    expect(mockRender).not.toHaveBeenCalled()
  })

  it('swaps mermaid code blocks for MermaidBlock and adds CopyButton to other code blocks', async () => {
    const html = `
      <h2 id="overview"><a id="^h1"></a>Overview</h2>
      <p>See <a class="wikilink" href="/p/Deploy">Deploy</a> and <span class="wikilink wikilink-missing" data-title="Missing">Missing</span>.</p>
      <pre><code class="language-mermaid">flowchart LR
  A --&gt; B</code></pre>
      <pre><code class="language-rust">fn main() {
    println!("hi &lt;world&gt;");
}</code></pre>
      <pre><code>plain text block</code></pre>
    `

    const { container } = render(PageContent, { html })
    await settle()

    // Mermaid code block replaced with MermaidBlock
    expect(container.querySelector('pre code.language-mermaid')).toBeNull()
    expect(container.querySelector('[data-testid="rendered-mermaid"]')).toBeTruthy()
    expect(screen.getByText('Mermaid diagram')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Open full size' })).toBeTruthy()
    expect(factorySpy).toHaveBeenCalledTimes(1)
    expect(mockInitialize).toHaveBeenCalledWith(expect.objectContaining({ securityLevel: 'strict' }))
    expect(mockRender).toHaveBeenCalledTimes(1)
    expect(mockRender.mock.calls[0][1]).toContain('A --> B')

    // Other code blocks get a language bar and CopyButton
    const codeBlocks = container.querySelectorAll('.code-block')
    expect(codeBlocks.length).toBe(2)
    expect(codeBlocks[0].querySelector('.code-block-lang')?.textContent).toBe('rust')
    expect(codeBlocks[1].querySelector('.code-block-lang')?.textContent).toBe('')

    const copyButtons = screen.getAllByRole('button', { name: 'Copy' })
    expect(copyButtons.length).toBe(2)

    await fireEvent.click(copyButtons[0])
    await vi.advanceTimersByTimeAsync(0)
    expect(writeText).toHaveBeenCalledWith('fn main() {\n    println!("hi <world>");\n}')
  })

  it('updates mounted MermaidBlock and CopyButton when html prop changes', async () => {
    const { container, rerender } = render(PageContent, {
      html: '<pre><code class="language-js">const a = 1</code></pre>',
    })
    await settle()

    expect(container.querySelectorAll('.code-block').length).toBe(1)
    expect(container.querySelector('[data-testid="rendered-mermaid"]')).toBeNull()

    await rerender({
      html: '<pre><code class="language-mermaid">graph TD\nX-->Y</code></pre>',
    })
    await settle()

    expect(container.querySelectorAll('.code-block').length).toBe(0)
    expect(container.querySelector('[data-testid="rendered-mermaid"]')).toBeTruthy()
  })

  describe('a missing [[wiki link]] (review finding Minor 12)', () => {
    const html =
      '<p>See <span class="wikilink wikilink-missing" data-title="No Such Page">No Such Page</span>, ' +
      '<span class="wikilink wikilink-missing" data-title="Spaced out &amp; more">alias text</span> and ' +
      '<span class="wikilink wikilink-missing" data-title="Secret" data-space="sec">Secret</span>.</p>'
    const props = { html, createTitle: (t) => `Create the page "${t}"`, missingTitle: 'No page has this title.' }

    it('is a link to New page with the title filled in, for people who can create pages', async () => {
      const { container } = render(PageContent, { ...props, createIn: 'eng' })
      await settle()
      const links = container.querySelectorAll('a.wikilink-missing')
      expect(links).toHaveLength(2)
      expect(links[0].getAttribute('href')).toBe('/s/eng/new?title=No%20Such%20Page')
      expect(links[0].textContent).toBe('No Such Page')
      expect(links[0].getAttribute('title')).toBe('Create the page "No Such Page"')
      // The shown text is the alias; the title in the link is the page's title.
      expect(links[1].getAttribute('href')).toBe('/s/eng/new?title=Spaced%20out%20%26%20more')
      expect(links[1].textContent).toBe('alias text')
    })

    it('leaves a link into another space as text: the page may exist there, hidden from you', async () => {
      const { container } = render(PageContent, { ...props, createIn: 'eng' })
      await settle()
      const other = container.querySelector('span.wikilink-missing[data-space="sec"]')
      expect(other).toBeTruthy()
      expect(other.getAttribute('title')).toBe('No page has this title.')
    })

    it('is plain text for viewers (no createIn)', async () => {
      const { container } = render(PageContent, props)
      await settle()
      expect(container.querySelector('a.wikilink-missing')).toBeNull()
      const spans = container.querySelectorAll('span.wikilink-missing')
      expect(spans).toHaveLength(3)
      expect(spans[0].getAttribute('title')).toBe('No page has this title.')
    })
  })

  it('leaves heading, block, and footnote anchors intact and clickable', async () => {
    const html = `
      <h2 id="steps"><a id="^s1"></a>Steps</h2>
      <p id="^para-1">Jump to <a href="#steps">Steps</a> or note<sup class="footnote-ref"><a href="#fn-1" id="fnref-1">1</a></sup>.</p>
      <section class="footnotes"><ol><li id="fn-1"><p>Footnote body <a href="#fnref-1" class="footnote-backref">↩</a></p></li></ol></section>
    `

    const { container } = render(PageContent, { html })
    await tick()

    expect(container.querySelector('h2#steps')).toBeTruthy()
    expect(container.querySelector('a[id="^s1"]')).toBeTruthy()
    expect(container.querySelector('p[id="^para-1"]')).toBeTruthy()
    expect(container.querySelector('li#fn-1')).toBeTruthy()

    const anchorLink = screen.getByRole('link', { name: 'Steps' })
    expect(anchorLink.getAttribute('href')).toBe('#steps')
    const clickEvent = new MouseEvent('click', { bubbles: true, cancelable: true })
    anchorLink.dispatchEvent(clickEvent)
    expect(clickEvent.defaultPrevented).toBe(false)
  })
})
