import type { PatchFormat } from '@/api/types'

export const MAX_PATCH_BYTES = 5 * 1024 * 1024

export const FORMAT_LABEL: Record<PatchFormat, string> = {
  of: 'Option file',
  csv: 'CSV',
  json: 'JSON',
}

// Option files usually have no extension (KONAMI-WE6FE-...), so that is the fallback.
export function detectFormat(fileName: string): PatchFormat {
  const lower = fileName.toLowerCase()
  if (lower.endsWith('.csv')) return 'csv'
  if (lower.endsWith('.json')) return 'json'
  return 'of'
}

export function defaultName(fileName: string): string {
  return fileName.replace(/\.(csv|json)$/i, '').trim()
}

export const isValidHash = (hash: string): boolean => hash === '' || /^[0-9a-f]{32}$/i.test(hash)
