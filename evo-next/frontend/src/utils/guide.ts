export const GUIDE_TITLE_MAX = 80
export const GUIDE_BODY_MAX = 100_000
export const MAX_GUIDE_IMAGE_BYTES = 2 * 1024 * 1024
export const ALLOWED_GUIDE_IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp']

export function validateGuideImage(file: { type: string; size: number }): string | null {
  if (!ALLOWED_GUIDE_IMAGE_TYPES.includes(file.type)) return 'Formato no permitido. Usa PNG, JPG, GIF o WebP'
  if (file.size > MAX_GUIDE_IMAGE_BYTES) return 'La imagen supera el límite de 2 MB'
  return null
}

export function validateGuideTitle(title: string): string | null {
  const len = title.trim().length
  if (len < 1 || len > GUIDE_TITLE_MAX) return `El título debe tener entre 1 y ${GUIDE_TITLE_MAX} caracteres`
  return null
}

export function validateGuideBody(body: string): string | null {
  return body.length > GUIDE_BODY_MAX ? `El contenido supera los ${GUIDE_BODY_MAX} caracteres` : null
}

export interface TextEdit { value: string; selStart: number; selEnd: number }

// Wraps the selection (or a placeholder) with markers, e.g. **text**.
export function wrapSelection(value: string, start: number, end: number, before: string, after: string, placeholder: string): TextEdit {
  const text = value.slice(start, end) || placeholder
  const next = value.slice(0, start) + before + text + after + value.slice(end)
  return { value: next, selStart: start + before.length, selEnd: start + before.length + text.length }
}

// Prefixes every line touched by the selection (heading, list items).
export function prefixLines(value: string, start: number, end: number, prefix: string): TextEdit {
  const lineStart = value.lastIndexOf('\n', start - 1) + 1
  const nl = value.indexOf('\n', end)
  const lineEnd = nl === -1 ? value.length : nl
  const block = value.slice(lineStart, lineEnd).split('\n').map((l) => prefix + l).join('\n')
  return { value: value.slice(0, lineStart) + block + value.slice(lineEnd), selStart: lineStart, selEnd: lineStart + block.length }
}

export function insertAt(value: string, pos: number, text: string): TextEdit {
  const end = pos + text.length
  return { value: value.slice(0, pos) + text + value.slice(pos), selStart: end, selEnd: end }
}
