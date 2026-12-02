import type { ProfileUpdate } from '@/api/profileTypes'

export const ALIAS_MAX = 20
export const MESSAGE_MAX = 40
export const MAX_AVATAR_BYTES = 512 * 1024
export const ALLOWED_AVATAR_TYPES = ['image/png', 'image/jpeg', 'image/gif']

export interface ProfileFormState {
  alias: string
  message: string
  nationality: string
  country: string
  favTeam1: number | null
  favTeam2: number | null
}

export type ProfileErrors = Partial<Record<'alias' | 'message' | 'nationality' | 'country' | 'favTeams', string>>

// Same ranges as the backend (Unicode Cf inside the BMP); keep in sync with profiles/input.rs.
function isFormatChar(cp: number): boolean {
  return cp === 0x00ad || (cp >= 0x0600 && cp <= 0x0605) || cp === 0x061c || cp === 0x06dd || cp === 0x070f
    || (cp >= 0x0890 && cp <= 0x0891) || cp === 0x08e2 || cp === 0x180e || (cp >= 0x200b && cp <= 0x200f)
    || (cp >= 0x202a && cp <= 0x202e) || (cp >= 0x2060 && cp <= 0x2064) || (cp >= 0x2066 && cp <= 0x206f)
    || cp === 0xfeff || (cp >= 0xfff9 && cp <= 0xfffb)
}

function forbiddenReason(char: string): string | null {
  const cp = char.codePointAt(0) ?? 0
  if (cp <= 0x1f || (cp >= 0x7f && cp <= 0x9f)) return 'caracteres de control'
  if ('<>&"\'`'.includes(char)) return 'los caracteres < > & " \' `'
  if (cp > 0xffff) return 'emojis ni caracteres fuera del plano básico'
  if (isFormatChar(cp)) return 'caracteres invisibles o de control bidireccional'
  return null
}

// String.trim() also strips U+FEFF, which the backend keeps and rejects, so trim whitespace only.
const trimWhitespace = (raw: string): string => raw.replace(/^[^\S\uFEFF]+|[^\S\uFEFF]+$/g, '')

function validateText(raw: string, label: string, max: number): string | undefined {
  const value = trimWhitespace(raw)
  if ([...value].length > max) return `${label} admite como máximo ${max} caracteres`
  for (const char of value) {
    const reason = forbiddenReason(char)
    if (reason) return `${label} no puede contener ${reason}`
  }
  return undefined
}

const validPlace = (value: string, countries: string[]) => value === '' || countries.includes(value)

export function validateProfileForm(form: ProfileFormState, countries: string[]): ProfileErrors {
  const errors: ProfileErrors = {}
  const alias = validateText(form.alias, 'El alias', ALIAS_MAX)
  const message = validateText(form.message, 'El mensaje', MESSAGE_MAX)
  if (alias) errors.alias = alias
  if (message) errors.message = message
  if (!validPlace(form.nationality, countries)) errors.nationality = 'Elige una nacionalidad de la lista'
  if (!validPlace(form.country, countries)) errors.country = 'Elige un país de la lista'
  if (form.favTeam1 !== null && form.favTeam1 === form.favTeam2) errors.favTeams = 'Los equipos favoritos deben ser distintos'
  return errors
}

// Unset teams are omitted: the endpoint clears every field that is not sent.
export function toProfileUpdate(form: ProfileFormState): ProfileUpdate {
  return {
    alias: form.alias.trim(),
    message: form.message.trim(),
    nationality: form.nationality,
    country: form.country,
    ...(form.favTeam1 !== null ? { favTeam1: form.favTeam1 } : {}),
    ...(form.favTeam2 !== null ? { favTeam2: form.favTeam2 } : {}),
  }
}

export function validateAvatar(file: { type: string; size: number }): string | null {
  if (!ALLOWED_AVATAR_TYPES.includes(file.type)) return 'Formato no permitido. Usa PNG, JPG o GIF'
  if (file.size > MAX_AVATAR_BYTES) return 'El avatar supera el límite de 512 KB'
  return null
}
