// The page view's window-wide file drag and drop, loaded after the page renders and only for editors,
// so the Page first load does not carry it (FRONTEND rule 11). Returns the cleanup.
export function watchPageDrop({ onactive, onfiles }) {
  let depth = 0
  const hasFiles = (e) => {
    const dt = e.dataTransfer
    if (!dt) return false
    return (dt.files && dt.files.length > 0) || Array.from(dt.types ?? []).includes('Files')
  }
  const handlers = {
    dragenter(e) {
      if (!hasFiles(e)) return
      e.preventDefault()
      depth += 1
      onactive(true)
    },
    dragover(e) {
      if (!hasFiles(e)) return
      e.preventDefault()
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'
      onactive(true)
    },
    dragleave(e) {
      if (!hasFiles(e) && depth === 0) return
      depth = Math.max(0, depth - 1)
      if (depth === 0) onactive(false)
    },
    drop(e) {
      const files = Array.from(e.dataTransfer?.files ?? [])
      if (!hasFiles(e) && files.length === 0) return
      depth = 0
      onactive(false)
      if (e.defaultPrevented) return
      e.preventDefault()
      if (files.length > 0) onfiles(files)
    },
  }
  for (const [type, fn] of Object.entries(handlers)) window.addEventListener(type, fn)
  return () => {
    for (const [type, fn] of Object.entries(handlers)) window.removeEventListener(type, fn)
  }
}
