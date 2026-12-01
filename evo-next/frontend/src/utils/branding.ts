export const MAX_LOGO_BYTES = 1024 * 1024
export const ALLOWED_LOGO_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp']
export const SITE_NAME_MAX = 40

// SVG is rejected on purpose: it can carry scripts.
export function validateLogo(file: { type: string; size: number }): string | null {
  if (file.type === 'image/svg+xml') return 'No se permite SVG por seguridad. Usa PNG, JPG, GIF o WebP'
  if (!ALLOWED_LOGO_TYPES.includes(file.type)) return 'Formato no permitido. Usa PNG, JPG, GIF o WebP'
  if (file.size > MAX_LOGO_BYTES) return 'El logo supera el límite de 1 MB'
  return null
}

export function validateSiteName(name: string): string | null {
  const len = name.trim().length
  if (len < 1 || len > SITE_NAME_MAX) return `El nombre debe tener entre 1 y ${SITE_NAME_MAX} caracteres`
  return null
}
