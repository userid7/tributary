export function fileName(file) {
  return file?.filename ?? file?.name ?? ''
}

export function fileHref(file) {
  return file?.url ?? file?.href ?? '#'
}

export function uploaderName(file) {
  return file?.uploaded_by?.display_name ?? file?.uploaded_by?.username ?? file?.uploader ?? ''
}

export function fileExtension(name) {
  const clean = String(name ?? '').trim()
  const idx = clean.lastIndexOf('.')
  if (idx <= 0 || idx === clean.length - 1) return 'FILE'
  return clean.slice(idx + 1, idx + 6).toUpperCase()
}

export function isImageAttachment(file) {
  const mime = String(file?.mime ?? '').toLowerCase()
  return mime.startsWith('image/') && mime !== 'image/svg+xml'
}

export function formatSize(bytes) {
  const n = Number(bytes) || 0
  if (n < 1024) return `${n} B`
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} KB`
  return `${Number((n / (1024 * 1024)).toFixed(1))} MB`
}

export function formatMbProgress(bytes) {
  return ((Number(bytes) || 0) / (1024 * 1024)).toFixed(1)
}

export function bytesToMaxMb(bytes) {
  const n = Number(bytes)
  if (!Number.isFinite(n) || n <= 0) return 25
  return Math.max(1, Math.ceil(n / (1024 * 1024)))
}
