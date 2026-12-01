import { vi } from 'vitest'
import type { Member, RoleAssignment, RolesCatalog, AuditEntry } from '@/api/adminTypes'

export type Handler = (init: RequestInit | undefined) => Response | Promise<Response>

// Routes by "METHOD path" (query included) so tests do not depend on call order.
export function mockRoutes(routes: Record<string, Handler>) {
  const f = vi.fn((url: string, init?: RequestInit) => {
    const h = routes[`${init?.method ?? 'GET'} ${url}`]
    return Promise.resolve(h ? h(init) : new Response(null, { status: 404 }))
  })
  vi.stubGlobal('fetch', f)
  return f
}

export const callsTo = (f: ReturnType<typeof mockRoutes>, key: string) =>
  f.mock.calls.filter(([u, i]) => `${(i as RequestInit | undefined)?.method ?? 'GET'} ${u}` === key)

export const bodyOf = (call: unknown[] | undefined) => JSON.parse(String((call?.[1] as RequestInit).body))

export const problem = (status: number, detail: string) => ({ type: 'x', title: 'Err', status, detail })

export const member = (id: number, over: Partial<Member> = {}): Member => ({
  id, name: `Player${id}`, mail: null, joinDate: '2026-03-05T10:00:00Z', status: 'pending',
  rejectReason: null, activeBan: null, roles: [], ...over,
})

export const sessionUser = (permissions: string[]) => ({ id: 1, name: 'me', isAdmin: false, roles: [] as string[], permissions })

export const catalogFixture: RolesCatalog = {
  roles: [
    { key: 'admin', label: 'Administrador', permissions: ['roles.manage', 'players.ban'] },
    { key: 'moderator', label: 'Moderador', permissions: ['players.ban'] },
    { key: 'organizer', label: 'Organizador de torneos', permissions: ['tournaments.manage'] },
  ],
  permissions: [
    { key: 'roles.manage', label: 'Gestionar roles' },
    { key: 'players.ban', label: 'Banear jugadores' },
    { key: 'tournaments.manage', label: 'Gestionar torneos' },
  ],
}

export const assignment = (playerId: number, over: Partial<RoleAssignment> = {}): RoleAssignment => ({
  playerId, name: `P${playerId}`, roles: [], implicitRoles: [], implicitPermissions: [], ...over,
})

export const auditEntry = (id: number, over: Partial<AuditEntry> = {}): AuditEntry => ({
  id, actorId: 1, actorName: 'Admin', action: 'member.ban', targetId: 2, targetName: 'Rival', details: null,
  createdAt: '2026-03-05T14:30:00Z', ...over,
})
