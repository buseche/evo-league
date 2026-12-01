import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import AdminRolesView from '@/views/AdminRolesView.vue'
import { useAuthStore } from '@/stores/auth'
import { jsonResponse } from './fixtures'
import { assignment, bodyOf, callsTo, catalogFixture, mockRoutes, problem, sessionUser, type Handler } from './adminFixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const LIST = 'GET /api/admin/roles/assignments'

async function mountView(items = [assignment(1, { name: 'Me' }), assignment(2, { name: 'Ike', roles: ['moderator'], implicitRoles: ['admin'], implicitPermissions: ['server.restart'] })], extra: Record<string, Handler> = {}) {
  const f = mockRoutes({
    'GET /api/admin/roles': () => jsonResponse(catalogFixture),
    [LIST]: () => jsonResponse({ items, nextCursor: null }),
    ...extra,
  })
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = sessionUser(['roles.manage'])
  const w = mount(AdminRolesView, { global: { plugins: [pinia] } })
  await flushPromises()
  return { w, f }
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('AdminRolesView', () => {
  it('renders the role x permission matrix with check marks', async () => {
    const { w } = await mountView()
    expect(w.findAll('[data-test^="role-col-"]').map((c) => c.text())).toEqual(['Administrador', 'Moderador', 'Organizador de torneos'])
    expect(w.findAll('[data-test^="perm-row-"]')).toHaveLength(3)
    expect(w.find('[data-test="has-admin-roles.manage"]').exists()).toBe(true)
    expect(w.find('[data-test="has-moderator-roles.manage"]').exists()).toBe(false)
    expect(w.find('[data-test="has-organizer-tournaments.manage"]').exists()).toBe(true)
  })

  it('lists assignments with checkboxes reflecting current roles', async () => {
    const { w } = await mountView()
    const rows = w.findAll('[data-test="assignment-row"]')
    expect(rows).toHaveLength(2)
    expect((rows[1]!.find('[data-test="role-moderator"]').element as HTMLInputElement).checked).toBe(true)
    expect((rows[1]!.find('[data-test="role-admin"]').element as HTMLInputElement).checked).toBe(false)
  })

  it('shows implicit roles and permissions as read-only badges with the legacy tooltip', async () => {
    const { w } = await mountView()
    const role = w.find('[data-test="implicit-role"]')
    const perm = w.find('[data-test="implicit-permission"]')
    expect(role.text()).toBe('Administrador')
    expect(role.attributes('title')).toBe('Heredado del sistema anterior (solo lectura)')
    expect(perm.text()).toBe('server.restart')
    expect(perm.attributes('title')).toBe('Heredado del sistema anterior (solo lectura)')
  })

  it('makes the current user row read-only with a note', async () => {
    const { w } = await mountView()
    const own = w.findAll('[data-test="assignment-row"]')[0]!
    expect(own.find('[data-test="self-note"]').exists()).toBe(true)
    expect(own.find('[data-test="role-admin"]').attributes('disabled')).toBeDefined()
    expect(own.find('[data-test="save"]').attributes('disabled')).toBeDefined()
    expect(w.findAll('[data-test="assignment-row"]')[1]!.find('[data-test="self-note"]').exists()).toBe(false)
  })

  it('saves the selected roles per person and updates the row', async () => {
    const { w, f } = await mountView(undefined, {
      'PUT /api/admin/roles/assignments/2': () => jsonResponse(assignment(2, { name: 'Ike', roles: ['moderator', 'organizer'] })),
    })
    const row = w.findAll('[data-test="assignment-row"]')[1]!
    expect(row.find('[data-test="save"]').attributes('disabled')).toBeDefined()
    await row.find('[data-test="role-organizer"]').setValue(true)
    expect(row.find('[data-test="save"]').attributes('disabled')).toBeUndefined()
    await row.find('[data-test="save"]').trigger('click')
    await flushPromises()
    expect(bodyOf(callsTo(f, 'PUT /api/admin/roles/assignments/2')[0])).toEqual({ roles: ['moderator', 'organizer'] })
    expect(w.findAll('[data-test="assignment-row"]')[1]!.find('[data-test="save"]').attributes('disabled')).toBeDefined()
    expect(w.find('[data-test="row-error"]').exists()).toBe(false)
    expect(notify.success).toHaveBeenCalledWith('Roles guardados')
  })

  it.each([[409, 'No puedes quitar al ultimo administrador'], [422, 'Rol desconocido']])('shows the %i message inline on that row', async (status, detail) => {
    const { w } = await mountView(undefined, { 'PUT /api/admin/roles/assignments/2': () => jsonResponse(problem(status, detail), status) })
    const row = w.findAll('[data-test="assignment-row"]')[1]!
    await row.find('[data-test="role-admin"]').setValue(true)
    await row.find('[data-test="save"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-test="assignment-row"]')[1]!.find('[data-test="row-error"]').text()).toBe(detail)
    expect(notify.success).not.toHaveBeenCalled()
    expect(w.findAll('[data-test="assignment-row"]')[0]!.find('[data-test="row-error"]').exists()).toBe(false)
  })

  it('searches with debounce using q and paginates with the cursor', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    const { w, f } = await mountView(undefined, {
      [`${LIST}?q=ik`]: () => jsonResponse({ items: [assignment(5, { name: 'Ike' })], nextCursor: 5 }),
      [`${LIST}?q=ik&cursor=5`]: () => jsonResponse({ items: [assignment(6, { name: 'Ikaro' })], nextCursor: null }),
    })
    await w.find('[data-test="search"]').setValue('ik')
    expect(callsTo(f, `${LIST}?q=ik`)).toHaveLength(0)
    await vi.advanceTimersByTimeAsync(301)
    await flushPromises()
    expect(w.findAll('[data-test="assignment-row"]')).toHaveLength(1)
    await w.find('[data-test="load-more"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-test="assignment-row"]')).toHaveLength(2)
    vi.useRealTimers()
  })

  it('shows a load error', async () => {
    const { w } = await mountView(undefined, { 'GET /api/admin/roles': () => jsonResponse(problem(403, 'Sin permiso'), 403) })
    expect(w.find('[data-test="error"]').text()).toBe('Sin permiso')
  })
})
