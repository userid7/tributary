import { theme } from './theme.svelte.js'

// Mermaid is ~600 KB+; import it dynamically only when a diagram is rendered.
let modPromise = null
let configuredTheme = null
let nextId = 0
let observerStarted = false
const targets = new Map()

const THEME_VAR_MAP = {
  background: '--surface',
  primaryColor: '--sel-bg',
  primaryTextColor: '--ink',
  primaryBorderColor: '--sel-line',
  secondaryColor: '--sunken',
  secondaryTextColor: '--ink',
  secondaryBorderColor: '--line-strong',
  tertiaryColor: '--chrome',
  tertiaryTextColor: '--ink',
  tertiaryBorderColor: '--line',
  lineColor: '--line-strong',
  textColor: '--ink',
  mainBkg: '--sel-bg',
  nodeBkg: '--sel-bg',
  nodeBorder: '--sel-line',
  clusterBkg: '--chrome',
  clusterBorder: '--line',
  edgeLabelBackground: '--surface',
  noteBkgColor: '--accent-tint',
  noteTextColor: '--accent-ink',
  noteBorderColor: '--accent-line',
  fontFamily: '--font-sans',
  fontSize: '--t-ui',
}

function readThemeVariables(activeTheme) {
  const vars = {
    darkMode: activeTheme === 'dark',
  }
  if (typeof document === 'undefined' || typeof getComputedStyle !== 'function') {
    return vars
  }
  const styles = getComputedStyle(document.documentElement)
  for (const [key, cssVar] of Object.entries(THEME_VAR_MAP)) {
    const value = styles.getPropertyValue(cssVar).trim()
    if (value) {
      vars[key] = value
    }
  }
  return vars
}

function activeThemeName() {
  if (typeof document !== 'undefined') {
    const attr = document.documentElement.getAttribute('data-theme')
    if (attr === 'light' || attr === 'dark') {
      return attr
    }
  }
  return theme.current
}

async function getMermaid() {
  modPromise ??= import('mermaid').then((m) => m.default ?? m)
  const mermaid = await modPromise
  const active = activeThemeName()
  if (configuredTheme !== active) {
    configuredTheme = active
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: 'strict',
      theme: 'base',
      themeVariables: readThemeVariables(active),
    })
  }
  return mermaid
}

function ensureThemeObserver() {
  if (observerStarted || typeof MutationObserver === 'undefined' || typeof document === 'undefined') {
    return
  }
  observerStarted = true
  const observer = new MutationObserver((mutations) => {
    for (const m of mutations) {
      if (m.attributeName === 'data-theme') {
        for (const [el, src] of targets.entries()) {
          if (!el.isConnected) {
            targets.delete(el)
            continue
          }
          void renderMermaid(src, el)
        }
        break
      }
    }
  })
  observer.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['data-theme'],
  })
}

/**
 * Lazy-load Mermaid on first use and render `src` to SVG.
 * When `el` is provided, updates `el` and re-renders it on theme changes.
 * Never throws; returns `{ ok: true, svg }` or `{ ok: false, error }`.
 */
export async function renderMermaid(src, el) {
  if (el) {
    targets.set(el, src)
    ensureThemeObserver()
  }
  try {
    const mermaid = await getMermaid()
    const { svg } = await mermaid.render(`trib-mermaid-${nextId++}`, src)
    if (el) {
      el.innerHTML = svg
      el.classList.remove('mermaid-error')
    }
    return { ok: true, svg }
  } catch (err) {
    const raw = err?.message ?? String(err ?? 'Unknown diagram error')
    const error = raw.startsWith('Diagram error:') ? raw : `Diagram error: ${raw}`
    if (el) {
      el.textContent = error
      el.classList.add('mermaid-error')
    }
    return { ok: false, error }
  }
}
