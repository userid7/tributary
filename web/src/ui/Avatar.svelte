<script>
  let { name = '', size = 24, decorative = false } = $props()

  function getInitials(raw) {
    const words = String(raw ?? '')
      .trim()
      .split(/\s+/)
      .filter(Boolean)
    if (words.length === 0) return '?'
    if (words.length === 1) return words[0][0].toUpperCase()
    return (words[0][0] + words[1][0]).toUpperCase()
  }

  let px = $derived(Number(size) === 30 ? 30 : 24)
  let initials = $derived(getInitials(name))
  let accessibleName = $derived(String(name ?? '').trim() || undefined)
</script>

<span
  class="avatar"
  data-size={px}
  role={decorative ? undefined : 'img'}
  aria-label={decorative ? undefined : accessibleName}
  aria-hidden={decorative ? 'true' : undefined}
  title={decorative ? undefined : accessibleName}
>
  {initials}
</span>

<style>
  .avatar {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    width: var(--avatar-sm);
    height: var(--avatar-sm);
    background: var(--sunken);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    font-size: var(--t-small);
    line-height: 1;
    font-weight: 600;
    user-select: none;
  }

  .avatar[data-size='30'] {
    width: var(--avatar-md);
    height: var(--avatar-md);
    font-size: var(--t-ui);
  }
</style>
