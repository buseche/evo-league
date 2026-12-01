import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import AdminAuditView from '@/views/AdminAuditView.vue'
import { jsonResponse } from './fixtures'
import { auditEntry, callsTo, mockRoutes, problem, type Handler } from './adminFixtures'

async function mountView(routes: Record<string, Handler>) {
  const f = mockRoutes(routes)
  const w = mount(AdminAuditView)
  await flushPromises()
  return { w, f }
}

beforeEach(() => vi.unstubAllGlobals())

describe('AdminAuditView', () => {
  it('renders entries in server order with human labels and the raw fallback', async () => {
    const actions = ['role.assign', 'member.approve', 'member.reject', 'member.ban', 'member.unban', 'member.warn', 'member.ban_expired', 'server.restart', 'setup.complete', 'setup.default_admin_disabled', 'security.default_admin_disabled', 'custom.thing']
    const { w } = await mountView({
      'GET /api/admin/audit': () => jsonResponse({ items: actions.map((a, i) => auditEntry(100 - i, { action: a })), nextCursor: null }),
    })
    const labels = w.findAll('[data-test="action"]').map((c) => c.text())
    expect(labels).toEqual(['Asignación de roles', 'Miembro aprobado', 'Miembro rechazado', 'Miembro baneado', 'Miembro desbaneado', 'Advertencia a miembro', 'Baneo vencido (automático)', 'Reinicio del servidor', 'Configuración inicial completada', 'Cuenta Admin por defecto desactivada (asistente)', 'Cuenta Admin por defecto desactivada (panel de seguridad)', 'custom.thing'])
    const first = w.find('[data-test="audit-row"]').text()
    expect(first).toContain('Admin')
    expect(first).toContain('Rival')
    expect(w.find('[data-test="load-more"]').exists()).toBe(false)
  })

  it('shows details as text, Sistema for a missing actor and a dash for a missing target', async () => {
    const { w } = await mountView({
      'GET /api/admin/audit': () => jsonResponse({ items: [auditEntry(1, { actorName: null, targetName: null, details: { days: 7 } })], nextCursor: null }),
    })
    const row = w.find('[data-test="audit-row"]')
    expect(row.text()).toContain('{"days":7}')
    expect(row.findAll('td')[1]!.text()).toBe('Sistema')
    expect(row.findAll('td')[3]!.text()).toBe('-')
  })

  it('loads more with the cursor and appends', async () => {
    const { w, f } = await mountView({
      'GET /api/admin/audit': () => jsonResponse({ items: [auditEntry(3), auditEntry(2)], nextCursor: 2 }),
      'GET /api/admin/audit?cursor=2': () => jsonResponse({ items: [auditEntry(1)], nextCursor: null }),
    })
    expect(w.findAll('[data-test="audit-row"]')).toHaveLength(2)
    await w.find('[data-test="load-more"]').trigger('click')
    await flushPromises()
    expect(callsTo(f, 'GET /api/admin/audit?cursor=2')).toHaveLength(1)
    expect(w.findAll('[data-test="audit-row"]')).toHaveLength(3)
    expect(w.find('[data-test="load-more"]').exists()).toBe(false)
  })

  it('shows the empty state and errors', async () => {
    const empty = await mountView({ 'GET /api/admin/audit': () => jsonResponse({ items: [], nextCursor: null }) })
    expect(empty.w.text()).toContain('Aún no hay actividad')
    const failed = await mountView({ 'GET /api/admin/audit': () => jsonResponse(problem(403, 'Sin permiso'), 403) })
    expect(failed.w.find('[data-test="error"]').text()).toBe('Sin permiso')
  })
})
