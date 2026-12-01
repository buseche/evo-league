export function formatDate(iso: string): string {
  const date = new Date(iso)
  // Invalid input must not render "Invalid Date" in the table.
  if (Number.isNaN(date.getTime())) return iso
  return date.toLocaleString('es-ES', { dateStyle: 'medium', timeStyle: 'short' })
}

export function formatSigned(n: number): string {
  return n > 0 ? `+${n}` : String(n)
}

export function signedClass(n: number): string {
  if (n > 0) return 'text-success'
  if (n < 0) return 'text-danger'
  return 'text-muted'
}

export function formatDay(iso: string): string {
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return iso
  return date.toLocaleDateString('es-ES', { dateStyle: 'medium' })
}

// Forum links are user-provided; anything but http(s) must not become an href.
export const isHttpUrl = (value: string): boolean => /^https?:\/\//i.test(value)
