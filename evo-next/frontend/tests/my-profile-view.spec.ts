import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import MyProfileView from '@/views/MyProfileView.vue'
import { useAuthStore } from '@/stores/auth'
import type { OwnerProfile } from '@/api/profileTypes'
import { jsonResponse } from './fixtures'
import { ownerProfile } from './profileFixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const COUNTRIES = ['Chile', 'Spain']
const TEAMS = [
  { index: 0, name: 'Alpha', abbr: 'ALP' },
  { index: 2, name: 'Beta', abbr: 'BET' },
]
const problem = (status: number, detail: string) => jsonResponse({ type: 'about:blank', title: 'x', status, detail }, status)

type Handler = (init: RequestInit | undefined) => Response
function stubApi(profile: OwnerProfile, overrides: Record<string, Handler> = {}) {
  const f = vi.fn((url: string, init?: RequestInit) => {
    const key = `${init?.method ?? 'GET'} ${url}`
    const custom = overrides[key]
    if (custom) return Promise.resolve(custom(init))
    if (key === 'GET /api/me/profile') return Promise.resolve(jsonResponse(profile))
    if (key === 'GET /api/countries') return Promise.resolve(jsonResponse(COUNTRIES))
    if (key === 'GET /api/teams') return Promise.resolve(jsonResponse(TEAMS))
    return Promise.resolve(problem(404, `unexpected ${key}`))
  })
  vi.stubGlobal('fetch', f)
  return f
}

async function mountView(profile: OwnerProfile, overrides: Record<string, Handler> = {}, attach = false) {
  const f = stubApi(profile, overrides)
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = { id: 5, name: 'ike', isAdmin: false, roles: [], permissions: [] }
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/me/profile', component: MyProfileView }, { path: '/players/:id', component: MyProfileView }] })
  await router.push('/me/profile')
  const w = mount(MyProfileView, { global: { plugins: [pinia, router] }, attachTo: attach ? document.body : undefined })
  await flushPromises()
  return { w, f }
}

const calls = (f: ReturnType<typeof vi.fn>, method: string, url: string) =>
  f.mock.calls.filter((c) => (c[1]?.method ?? 'GET') === method && c[0] === url)

async function pick(w: ReturnType<typeof mount>, type: string, size = 10) {
  const file = new File([new Uint8Array(size)], 'a.png', { type })
  const input = w.find('[data-test="avatar-file"]')
  Object.defineProperty(input.element, 'files', { value: [file], configurable: true })
  await input.trigger('change')
  return file
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
  URL.createObjectURL = vi.fn(() => 'blob:preview')
  URL.revokeObjectURL = vi.fn()
})

describe('MyProfileView form', () => {
  it('loads from /api/me/* only and prefills the form', async () => {
    const { w, f } = await mountView(ownerProfile())
    expect(f.mock.calls.every((c) => String(c[0]).startsWith('/api/me/') || c[0] === '/api/countries' || c[0] === '/api/teams')).toBe(true)
    expect((w.find('[data-test="alias"]').element as HTMLInputElement).value).toBe('Zizou')
    expect((w.find('[data-test="message"]').element as HTMLInputElement).value).toBe('hola')
    expect((w.find('[data-test="nationality"]').element as HTMLSelectElement).value).toBe('Spain')
    expect((w.find('[data-test="country"]').element as HTMLSelectElement).value).toBe('Chile')
    expect(w.find('[data-test="nationality"]').findAll('option').map((o) => o.text())).toContain('Chile')
  })

  it('blocks submit and shows inline errors for rejected characters and lengths', async () => {
    const { w, f } = await mountView(ownerProfile())
    await w.find('[data-test="alias"]').setValue('a<b')
    await w.find('[data-test="message"]').setValue('x'.repeat(41))
    await w.find('form[data-test="profile-form"]').trigger('submit')
    expect(w.find('[data-test="err-alias"]').exists()).toBe(true)
    expect(w.find('[data-test="err-message"]').exists()).toBe(true)
    expect(calls(f, 'PUT', '/api/me/profile')).toHaveLength(0)
  })

  it('PUTs the full profile, omits unset teams, and toasts on success', async () => {
    const saved = ownerProfile({ alias: 'Neo' })
    const { w, f } = await mountView(ownerProfile(), { 'PUT /api/me/profile': () => jsonResponse(saved) })
    await w.find('[data-test="alias"]').setValue('  Neo ')
    await w.find('[data-test="message"]').setValue('')
    await w.find('form[data-test="profile-form"]').trigger('submit')
    await flushPromises()
    const put = calls(f, 'PUT', '/api/me/profile')[0]
    expect(JSON.parse(put?.[1].body)).toEqual({ alias: 'Neo', message: '', nationality: 'Spain', country: 'Chile', favTeam1: 0 })
    expect(notify.success).toHaveBeenCalled()
  })

  it('surfaces a backend 422 message inline and does not toast', async () => {
    const { w } = await mountView(ownerProfile(), { 'PUT /api/me/profile': () => problem(422, 'alias must not contain emoji') })
    await w.find('form[data-test="profile-form"]').trigger('submit')
    await flushPromises()
    expect(w.find('[data-test="save-error"]').text()).toContain('alias must not contain emoji')
    expect(notify.success).not.toHaveBeenCalled()
  })

  it('lets any member pick favourite teams from /api/teams and never calls the admin api', async () => {
    const { w, f } = await mountView(ownerProfile({ favTeams: [null, null] }), { 'PUT /api/me/profile': () => jsonResponse(ownerProfile()) })
    const selects = w.findAll('[data-test="team"]')
    expect(selects).toHaveLength(2)
    expect(selects[0]!.findAll('option').map((o) => o.text())).toContain('BET Beta')
    await selects[0]!.setValue('2')
    await w.find('form[data-test="profile-form"]').trigger('submit')
    await flushPromises()
    expect(JSON.parse(calls(f, 'PUT', '/api/me/profile')[0]?.[1].body)).toMatchObject({ favTeam1: 2 })
    expect(f.mock.calls.some((c) => String(c[0]).includes('/api/admin/'))).toBe(false)
  })

  it('keeps unsaved edits when the avatar is uploaded or deleted', async () => {
    const { w } = await mountView(ownerProfile({ avatarUrl: '/api/me/avatar?v=abc' }), {
      'PUT /api/me/avatar': () => jsonResponse({ avatarUrl: '/api/me/avatar?v=new' }),
      'DELETE /api/me/avatar': () => new Response(null, { status: 204 }),
    })
    await w.find('[data-test="alias"]').setValue('Draft')
    await pick(w, 'image/png')
    await w.find('[data-test="avatar-upload"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="avatar-img"]').attributes('src')).toBe('/api/me/avatar?v=new')
    expect((w.find('[data-test="alias"]').element as HTMLInputElement).value).toBe('Draft')
    await w.find('[data-test="avatar-delete"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="avatar-img"]').exists()).toBe(false)
    expect((w.find('[data-test="alias"]').element as HTMLInputElement).value).toBe('Draft')
  })

  it('links to the public page of the player', async () => {
    const { w } = await mountView(ownerProfile())
    expect(w.find('[data-test="public-link"]').attributes('href')).toBe('/players/5')
  })

  it('shows a load error', async () => {
    const { w } = await mountView(ownerProfile(), { 'GET /api/me/profile': () => problem(500, 'boom') })
    expect(w.find('[data-test="error"]').text()).toContain('boom')
  })
})

describe('MyProfileView accessibility', () => {
  it('names the team selects and filters', async () => {
    const { w } = await mountView(ownerProfile())
    expect(w.findAll('[data-test="team"]').map((e) => e.attributes('aria-label'))).toEqual(['Equipo favorito 1', 'Equipo favorito 2'])
    expect(w.findAll('[data-test="team-filter"]').map((e) => e.attributes('aria-label'))).toEqual(['Filtrar Equipo favorito 1', 'Filtrar Equipo favorito 2'])
  })

  it('links invalid fields to their error and focuses the first invalid one on submit', async () => {
    const { w } = await mountView(ownerProfile(), {}, true)
    await w.find('[data-test="alias"]').setValue('a<b')
    await w.find('[data-test="message"]').setValue('x'.repeat(41))
    await w.find('form[data-test="profile-form"]').trigger('submit')
    await flushPromises()
    const alias = w.find('[data-test="alias"]')
    expect(alias.attributes('aria-invalid')).toBe('true')
    const errId = alias.attributes('aria-describedby') ?? ''
    expect(w.find(`#${errId}`).text()).toBe(w.find('[data-test="err-alias"]').text())
    expect(w.find('[data-test="message"]').attributes('aria-invalid')).toBe('true')
    expect(document.activeElement).toBe(alias.element)
    expect(w.find('[data-test="country"]').attributes('aria-invalid')).toBeUndefined()
    w.unmount()
  })

  it('announces a save error as an alert and focuses it', async () => {
    const { w } = await mountView(ownerProfile(), { 'PUT /api/me/profile': () => problem(422, 'alias must not contain emoji') }, true)
    await w.find('form[data-test="profile-form"]').trigger('submit')
    await flushPromises()
    const alert = w.find('[data-test="save-error"]')
    expect(alert.attributes('role')).toBe('alert')
    expect(document.activeElement).toBe(alert.element)
    w.unmount()
  })

  it('announces avatar errors as an alert', async () => {
    const { w } = await mountView(ownerProfile())
    await pick(w, 'image/webp')
    expect(w.find('[data-test="avatar-error"]').attributes('role')).toBe('alert')
  })
})

describe('MyProfileView avatar', () => {
  it('shows the stored avatar through the versioned url, or a placeholder', async () => {
    const a = await mountView(ownerProfile({ avatarUrl: '/api/me/avatar?v=abc' }))
    expect(a.w.find('[data-test="avatar-img"]').attributes('src')).toBe('/api/me/avatar?v=abc')
    const b = await mountView(ownerProfile({ avatarUrl: null }))
    expect(b.w.find('[data-test="avatar-img"]').exists()).toBe(false)
    expect(b.w.find('[data-test="avatar-delete"]').attributes('disabled')).toBeDefined()
  })

  it('pre-checks type and size on the client without uploading', async () => {
    const { w, f } = await mountView(ownerProfile())
    await pick(w, 'image/webp')
    expect(w.find('[data-test="avatar-error"]').text()).toContain('Formato')
    await pick(w, 'image/png', 512 * 1024 + 1)
    expect(w.find('[data-test="avatar-error"]').text()).toContain('512 KB')
    expect(w.find('[data-test="avatar-upload"]').attributes('disabled')).toBeDefined()
    expect(calls(f, 'PUT', '/api/me/avatar')).toHaveLength(0)
  })

  it('previews a valid pick, uploads it raw and swaps in the new cache-busted url', async () => {
    const { w, f } = await mountView(ownerProfile(), { 'PUT /api/me/avatar': () => jsonResponse({ avatarUrl: '/api/me/avatar?v=new' }) })
    const file = await pick(w, 'image/png')
    expect(w.find('[data-test="avatar-preview"]').attributes('src')).toBe('blob:preview')
    await w.find('[data-test="avatar-upload"]').trigger('click')
    await flushPromises()
    expect(calls(f, 'PUT', '/api/me/avatar')[0]?.[1].body).toBe(file)
    expect(w.find('[data-test="avatar-img"]').attributes('src')).toBe('/api/me/avatar?v=new')
    expect(w.find('[data-test="avatar-preview"]').exists()).toBe(false)
    expect(notify.success).toHaveBeenCalled()
  })

  it('surfaces a server rejection of the upload', async () => {
    const { w } = await mountView(ownerProfile(), { 'PUT /api/me/avatar': () => problem(415, 'unsupported image type') })
    await pick(w, 'image/png')
    await w.find('[data-test="avatar-upload"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="avatar-error"]').text()).toContain('unsupported image type')
  })

  it('clears a previous upload error when a new file is picked', async () => {
    const { w } = await mountView(ownerProfile(), { 'PUT /api/me/avatar': () => problem(415, 'unsupported image type') })
    await pick(w, 'image/png')
    await w.find('[data-test="avatar-upload"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="avatar-error"]').exists()).toBe(true)
    await pick(w, 'image/png')
    expect(w.find('[data-test="avatar-error"]').exists()).toBe(false)
  })

  it('asks for confirmation before deleting and honours a cancel', async () => {
    const del = () => new Response(null, { status: 204 })
    const { w, f } = await mountView(ownerProfile({ avatarUrl: '/api/me/avatar?v=abc' }), { 'DELETE /api/me/avatar': del })
    notify.confirm.mockResolvedValueOnce(false)
    await w.find('[data-test="avatar-delete"]').trigger('click')
    await flushPromises()
    expect(calls(f, 'DELETE', '/api/me/avatar')).toHaveLength(0)
    await w.find('[data-test="avatar-delete"]').trigger('click')
    await flushPromises()
    expect(notify.confirm).toHaveBeenCalledTimes(2)
    expect(calls(f, 'DELETE', '/api/me/avatar')).toHaveLength(1)
    expect(w.find('[data-test="avatar-img"]').exists()).toBe(false)
  })
})

describe('MyProfileView trophies and sanction', () => {
  it('renders medals, tournament titles and awards, or an empty state', async () => {
    const full = ownerProfile({ trophies: {
      seasonMedals: [{ season: 4, position: 1 }],
      tournamentTitles: [{ tournamentId: 9, name: 'Copa Evo', position: 2 }],
      awards: [{ type: 'mvp', title: 'MVP 2025', image: 'x.gif' }],
    } })
    const a = await mountView(full)
    const text = a.w.find('[data-test="trophies"]').text()
    expect(text).toContain('Temporada 4')
    expect(text).toContain('Copa Evo')
    expect(text).toContain('MVP 2025')
    expect(a.w.find('[data-test="trophies"] a').attributes('href')).toBe('/tournaments/9')
    const b = await mountView(ownerProfile())
    expect(b.w.find('[data-test="trophies-empty"]').exists()).toBe(true)
  })

  it('renders two awards that share type and title', async () => {
    const award = { type: 'mvp', title: 'MVP', image: 'x.gif' }
    const { w } = await mountView(ownerProfile({ trophies: { seasonMedals: [], tournamentTitles: [], awards: [award, award] } }))
    expect(w.findAll('[data-test="award"]')).toHaveLength(2)
  })

  it('shows the sanction banner with reason, expiry and a safe forum link', async () => {
    const sanction = { type: 'ban', reason: 'Insultos', expiresAt: '2030-01-05T00:00:00Z', forumLink: 'https://forum.example/t/1' }
    const a = await mountView(ownerProfile({ sanction }))
    const banner = a.w.find('[data-test="sanction"]')
    expect(banner.text()).toContain('Insultos')
    expect(banner.find('a').attributes('href')).toBe('https://forum.example/t/1')
    const b = await mountView(ownerProfile({ sanction: { ...sanction, forumLink: 'javascript:alert(1)', expiresAt: null } }))
    expect(b.w.find('[data-test="sanction"] a').exists()).toBe(false)
    expect(b.w.find('[data-test="sanction"]').text()).toContain('Permanente')
    const c = await mountView(ownerProfile())
    expect(c.w.find('[data-test="sanction"]').exists()).toBe(false)
  })

  it('shows the sixserver stats of the owner', async () => {
    const { w } = await mountView(ownerProfile())
    expect(w.findAll('[data-test="six-row"]')).toHaveLength(1)
  })
})
