export interface RoleDef {
  key: string
  label: string
  permissions: string[]
}

export interface PermissionDef {
  key: string
  label: string
}

export interface RolesCatalog {
  roles: RoleDef[]
  permissions: PermissionDef[]
}

export interface RoleAssignment {
  playerId: number
  name: string
  roles: string[]
  implicitRoles: string[]
  implicitPermissions: string[]
}

export interface Page<T> {
  items: T[]
  nextCursor: number | null
}

export interface AuditEntry {
  id: number
  actorId: number | null
  actorName: string | null
  action: string
  targetId: number | null
  targetName: string | null
  details: unknown
  createdAt: string
}

export type MemberStatus = 'pending' | 'active' | 'banned' | 'rejected'
export type MemberFilter = MemberStatus | 'all'

export interface ActiveBan {
  id: number
  reason: string
  expiresAt: string | null
  forumLink: string | null
}

export interface Member {
  id: number
  name: string
  mail: string | null
  joinDate: string | null
  status: MemberStatus
  rejectReason: string | null
  activeBan: ActiveBan | null
  roles: string[]
}

export interface MemberCounts {
  pending: number
  active: number
  banned: number
  rejected: number
}

export interface SanctionInput {
  reason: string
  days?: number
  forumLink?: string
}

export interface HistoryEntry {
  id: number
  type: 'W' | 'B' | 'I'
  active: boolean
  reason: string
  forumLink: string | null
  createdAt: string
  expiresAt: string | null
}
