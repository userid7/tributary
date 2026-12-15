export function isTypingTarget(el) {
  if (!el || typeof el !== 'object') return false
  const tag = el.tagName?.toUpperCase()
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true
  if (el.isContentEditable) return true
  if (typeof el.closest === 'function') {
    if (el.closest('[contenteditable="true"], [contenteditable=""], .ProseMirror')) return true
  }
  return false
}

export function registerSearchShortcut(onFocus) {
  const onKeyDown = (event) => {
    if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey) return
    if (isTypingTarget(event.target) || isTypingTarget(document.activeElement)) return
    if (document.querySelector('[role="dialog"][aria-modal="true"]')) return
    event.preventDefault()
    onFocus()
  }
  window.addEventListener('keydown', onKeyDown)
  return () => window.removeEventListener('keydown', onKeyDown)
}
