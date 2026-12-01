import type { PatchTeamRename } from '@/api/types'

export const MAX_TEAM_NAME = 96
export const MAX_TEAM_ABBR = 16

export function validateTeamEdit(name: string, abbr: string): { error: string | null; value: PatchTeamRename | null } {
  const n = name.trim()
  const a = abbr.trim()
  if (!n) return { error: 'El nombre no puede estar vacío', value: null }
  if (n.length > MAX_TEAM_NAME) return { error: `El nombre admite hasta ${MAX_TEAM_NAME} caracteres`, value: null }
  if (a.length > MAX_TEAM_ABBR) return { error: `La abreviatura admite hasta ${MAX_TEAM_ABBR} caracteres`, value: null }
  return { error: null, value: { name: n, abbr: a } }
}
