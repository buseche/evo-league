import { apiGet, apiPut } from './client'
import type { AuditEntry, Page, RoleAssignment, RolesCatalog } from './adminTypes'

function pageQuery(params: Record<string, string | number | null | undefined>): string {
  const qs = new URLSearchParams()
  for (const [k, v] of Object.entries(params)) if (v != null && v !== '') qs.set(k, String(v))
  const s = qs.toString()
  return s ? `?${s}` : ''
}

export const fetchRoles = () => apiGet<RolesCatalog>('/api/admin/roles')

export const fetchAssignments = (q: string, cursor: number | null = null) =>
  apiGet<Page<RoleAssignment>>(`/api/admin/roles/assignments${pageQuery({ q, cursor })}`)

export const saveAssignment = (playerId: number, roles: string[]) =>
  apiPut<RoleAssignment>(`/api/admin/roles/assignments/${playerId}`, { roles })

export const fetchAudit = (cursor: number | null = null) =>
  apiGet<Page<AuditEntry>>(`/api/admin/audit${pageQuery({ cursor })}`)
