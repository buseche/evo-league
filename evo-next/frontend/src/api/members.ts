import { apiGet, apiPost } from './client'
import type { HistoryEntry, Member, MemberCounts, MemberFilter, Page, SanctionInput } from './adminTypes'

export interface MemberQuery {
  status: MemberFilter
  q?: string
  cursor?: number | null
  limit?: number
}

export function fetchMembers(query: MemberQuery): Promise<Page<Member>> {
  const params = new URLSearchParams({ status: query.status })
  if (query.q) params.set('q', query.q)
  if (query.cursor != null) params.set('cursor', String(query.cursor))
  if (query.limit) params.set('limit', String(query.limit))
  return apiGet<Page<Member>>(`/api/admin/members?${params}`)
}

const base = (id: number) => `/api/admin/members/${id}`

export const fetchMemberCounts = () => apiGet<MemberCounts>('/api/admin/members/counts')
export const approveMember = (id: number) => apiPost<Member>(`${base(id)}/approve`)
export const rejectMember = (id: number, reason: string) => apiPost<Member>(`${base(id)}/reject`, { reason })
export const banMember = (id: number, body: SanctionInput) => apiPost<Member>(`${base(id)}/ban`, body)
export const unbanMember = (id: number) => apiPost<Member>(`${base(id)}/unban`)
export const warnMember = (id: number, body: SanctionInput) => apiPost<void>(`${base(id)}/warn`, body)
export const fetchMemberHistory = (id: number) => apiGet<HistoryEntry[]>(`${base(id)}/history`)
