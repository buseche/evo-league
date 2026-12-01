import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import SetupWizardView from '@/views/SetupWizardView.vue'
import { useAuthStore } from '@/stores/auth'
import { jsonResponse } from './fixtures'
import { notify, resetNotify } from './notifyMock'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const problem = (status: number, detail: string) => jsonResponse({ type: 'about:blank', title: 't', status, detail }, status)
const check = (status: 'ok' | 'warn' | 'fail', key = status) => ({ key, label: `Check ${key}`, status, detail: `detalle ${key}` })

type Handler = (init?: RequestInit) => Response
let handlers: Record<string, Handler>
let calls: Array<{ url: string; init?: RequestInit }>

function stubApi(over: Record<string, Handler> = {}) {
  handlers = {
    '/api/setup/verify': () => jsonResponse({ ok: true }),
    '/api/setup/checks': () => jsonResponse({ checks: [check('ok')], canContinue: true }),
    '/api/setup/complete': () => jsonResponse({ id: 1, name: 'root', roles: [], permissions: [] }, 201),
    '/api/auth/me': () => jsonResponse({ id: 1, name: 'root', isAdmin: false, roles: [], permissions: [] }),
    ...over,
  }
  calls = []
  vi.stubGlobal('fetch', vi.fn((url: string, init?: RequestInit) => {
    calls.push({ url, init })
    return Promise.resolve((handlers[url] ?? (() => problem(404, 'nope')))(init))
  }))
}

async function mountView() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' } }, { path: '/setup', component: SetupWizardView }] })
  await router.push('/setup')
  const replace = vi.spyOn(router, 'replace')
  const w = mount(SetupWizardView, { global: { plugins: [pinia, router] } })
  return { w, replace }
}

const T = (w: VueWrapper, sel: string) => w.find(`[data-test="${sel}"]`)
const activeStep = (w: VueWrapper) => w.findAll('[data-test="step"]').findIndex((s) => s.classes('active')) + 1

async function toStep2(w: VueWrapper) {
  await w.get('#setup-token').setValue('abc123')
  await w.get('form').trigger('submit')
  await flushPromises()
}

async function toStep3(w: VueWrapper) {
  await toStep2(w)
  await T(w, 'step2-next').trigger('click')
}

async function fillAdmin(w: VueWrapper, over: Partial<Record<'name' | 'pw' | 'confirm' | 'serial', string>> = {}) {
  await w.get('#setup-name').setValue(over.name ?? 'root')
  await w.get('#setup-password').setValue(over.pw ?? 'secret')
  await w.get('#setup-confirm').setValue(over.confirm ?? 'secret')
  if (over.serial) await w.get('#setup-serial').setValue(over.serial)
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
  localStorage.clear()
  sessionStorage.clear()
  stubApi()
})

describe('SetupWizardView step 1', () => {
  it('shows the log command, the restart note and a disabled Continuar while empty', async () => {
    const { w } = await mountView()
    expect(T(w, 'command').text()).toContain('docker compose logs evo-next | grep -i "setup"')
    expect(w.text()).toContain('se cambia en cada reinicio')
    expect(activeStep(w)).toBe(1)
    expect(T(w, 'step1-next').attributes('disabled')).toBeDefined()
  })

  it('normalizes pasted tokens to trimmed uppercase and sends them', async () => {
    const { w } = await mountView()
    await w.get('#setup-token').setValue('  ab c\n12 ')
    expect((w.get('#setup-token').element as HTMLInputElement).value).toBe('ABC12')
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(JSON.parse(calls[0]?.init?.body as string)).toEqual({ token: 'ABC12' })
  })

  it.each([[401, 'Token invalido'], [429, 'Demasiados intentos, espera']])('shows %i inline and stays on step 1', async (status, detail) => {
    stubApi({ '/api/setup/verify': () => problem(status, detail) })
    const { w } = await mountView()
    await toStep2(w)
    expect(T(w, 'error').text()).toBe(detail)
    expect(activeStep(w)).toBe(1)
  })

  it('copies the command and toasts', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    const { w } = await mountView()
    await T(w, 'copy').trigger('click')
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith('docker compose logs evo-next | grep -i "setup"')
    expect(notify.success).toHaveBeenCalled()
  })
})

describe('SetupWizardView step 2', () => {
  it('sends the token header, renders checks per status and a summary', async () => {
    stubApi({ '/api/setup/checks': () => jsonResponse({ checks: [check('ok'), check('warn'), check('fail')], canContinue: false }) })
    const { w } = await mountView()
    await toStep2(w)
    expect(activeStep(w)).toBe(2)
    const headers = calls.find((c) => c.url === '/api/setup/checks')?.init?.headers as Record<string, string>
    expect(headers['X-Setup-Token']).toBe('ABC123')
    expect(w.findAll('[data-test="check"]').map((c) => c.attributes('data-status'))).toEqual(['ok', 'warn', 'fail'])
    expect(w.find('.fa-check-circle.text-success').exists()).toBe(true)
    expect(w.find('.fa-exclamation-triangle.text-warning').exists()).toBe(true)
    expect(w.find('.fa-times-circle.text-danger').exists()).toBe(true)
    expect(w.text()).toContain('detalle fail')
    expect(T(w, 'summary').text()).toBe('1 correctas, 1 avisos, 1 fallos')
  })

  it('a failing check blocks Continuar', async () => {
    stubApi({ '/api/setup/checks': () => jsonResponse({ checks: [check('fail')], canContinue: false }) })
    const { w } = await mountView()
    await toStep2(w)
    expect(T(w, 'step2-next').attributes('disabled')).toBeDefined()
    expect(T(w, 'blocked').exists()).toBe(true)
  })

  it('warnings alone allow Continuar and recheck refetches', async () => {
    stubApi({ '/api/setup/checks': () => jsonResponse({ checks: [check('warn')], canContinue: true }) })
    const { w } = await mountView()
    await toStep2(w)
    expect(T(w, 'step2-next').attributes('disabled')).toBeUndefined()
    await T(w, 'recheck').trigger('click')
    await flushPromises()
    expect(calls.filter((c) => c.url === '/api/setup/checks')).toHaveLength(2)
  })

  it('back keeps the token typed in step 1', async () => {
    const { w } = await mountView()
    await toStep2(w)
    await T(w, 'back').trigger('click')
    expect(activeStep(w)).toBe(1)
    expect((w.get('#setup-token').element as HTMLInputElement).value).toBe('ABC123')
  })
})

describe('SetupWizardView step 3', () => {
  it('shows hints and the Admin info alert', async () => {
    const { w } = await mountView()
    await toStep3(w)
    expect(activeStep(w)).toBe(3)
    expect(w.text()).toContain('misma clave que usas en PES6')
    expect(w.text()).toContain('Solo si este administrador también jugará en el servidor')
    expect(T(w, 'admin-info').text()).toContain('Admin')
  })

  it('validates name, confirmation and 72 bytes before enabling submit', async () => {
    const { w } = await mountView()
    await toStep3(w)
    expect(T(w, 'submit').attributes('disabled')).toBeDefined()
    await fillAdmin(w, { name: 'bad name!' })
    expect(T(w, 'submit').attributes('disabled')).toBeDefined()
    expect(T(w, 'problems').text()).toContain('1-20 caracteres')
    await fillAdmin(w, { confirm: 'other' })
    expect(T(w, 'problems').text()).toContain('no coinciden')
    await fillAdmin(w, { pw: 'é'.repeat(37), confirm: 'é'.repeat(37) })
    expect(T(w, 'problems').text()).toContain('72 bytes')
    expect(T(w, 'submit').attributes('disabled')).toBeDefined()
    await fillAdmin(w)
    expect(T(w, 'submit').attributes('disabled')).toBeUndefined()
  })

  it('toggles password visibility', async () => {
    const { w } = await mountView()
    await toStep3(w)
    expect(w.get('#setup-password').attributes('type')).toBe('password')
    await T(w, 'toggle-password').trigger('click')
    expect(w.get('#setup-password').attributes('type')).toBe('text')
  })

  it('submits token, name, password and a normalized serial; omits an empty serial', async () => {
    const { w } = await mountView()
    await toStep3(w)
    await fillAdmin(w, { serial: 'abcde-abcde-abcde-abcde' })
    await T(w, 'submit').trigger('submit')
    await flushPromises()
    const body = JSON.parse(calls.find((c) => c.url === '/api/setup/complete')?.init?.body as string)
    expect(body).toEqual({ token: 'ABC123', name: 'root', password: 'secret', serial: 'ABCDEABCDEABCDEABCDE' })

    stubApi()
    const second = await mountView()
    await toStep3(second.w)
    await fillAdmin(second.w)
    await T(second.w, 'submit').trigger('submit')
    await flushPromises()
    const body2 = JSON.parse(calls.find((c) => c.url === '/api/setup/complete')?.init?.body as string)
    expect(body2).not.toHaveProperty('serial')
  })

  it('disables submit while pending', async () => {
    let release!: () => void
    stubApi()
    const original = fetch as unknown as (u: string, i?: RequestInit) => Promise<Response>
    vi.stubGlobal('fetch', vi.fn((url: string, init?: RequestInit) =>
      url === '/api/setup/complete' ? new Promise<Response>((r) => { release = () => r(jsonResponse({ id: 1 }, 201)) }) : original(url, init)))
    const { w } = await mountView()
    await toStep3(w)
    await fillAdmin(w)
    await T(w, 'submit').trigger('submit')
    await flushPromises()
    expect(T(w, 'submit').attributes('disabled')).toBeDefined()
    release()
    await flushPromises()
    expect(activeStep(w)).toBe(4)
  })

  it('maps 409 to a friendly message and keeps the form', async () => {
    stubApi({ '/api/setup/complete': () => problem(409, 'name taken') })
    const { w } = await mountView()
    await toStep3(w)
    await fillAdmin(w)
    await T(w, 'submit').trigger('submit')
    await flushPromises()
    expect(activeStep(w)).toBe(3)
    expect(T(w, 'error').text()).toContain('Ese nombre ya está en uso')
    expect(T(w, 'error').text()).toContain('name taken')
  })

  it('shows 422 detail inline and clears the password fields after any submit', async () => {
    stubApi({ '/api/setup/complete': () => problem(422, 'Nombre invalido') })
    const { w } = await mountView()
    await toStep3(w)
    await fillAdmin(w)
    await T(w, 'submit').trigger('submit')
    await flushPromises()
    expect(T(w, 'error').text()).toBe('Nombre invalido')
    expect((w.get('#setup-password').element as HTMLInputElement).value).toBe('')
  })

  it('back from step 3 clears passwords but keeps the name', async () => {
    const { w } = await mountView()
    await toStep3(w)
    await fillAdmin(w, { serial: 'abc' })
    await T(w, 'back').trigger('click')
    expect(activeStep(w)).toBe(2)
    await T(w, 'step2-next').trigger('click')
    expect((w.get('#setup-name').element as HTMLInputElement).value).toBe('root')
    expect((w.get('#setup-serial').element as HTMLInputElement).value).toBe('abc')
    expect((w.get('#setup-password').element as HTMLInputElement).value).toBe('')
    expect((w.get('#setup-confirm').element as HTMLInputElement).value).toBe('')
  })
})

describe('SetupWizardView step 4', () => {
  it('toasts success, then refreshes the session and goes home', async () => {
    const { w, replace } = await mountView()
    await toStep3(w)
    await fillAdmin(w)
    await T(w, 'submit').trigger('submit')
    await flushPromises()
    expect(activeStep(w)).toBe(4)
    expect(notify.success).toHaveBeenCalledWith('Superadministrador creado')
    expect(T(w, 'done-message').exists()).toBe(true)
    await T(w, 'enter').trigger('click')
    await flushPromises()
    expect(useAuthStore().user?.name).toBe('root')
    expect(replace).toHaveBeenCalledWith('/')
  })

  it('never persists secrets and clears the token after completion', async () => {
    const setItem = vi.spyOn(Storage.prototype, 'setItem')
    const { w } = await mountView()
    await toStep3(w)
    await fillAdmin(w)
    await T(w, 'submit').trigger('submit')
    await flushPromises()
    expect(setItem).not.toHaveBeenCalled()
    expect(JSON.stringify(location)).not.toContain('ABC123')
    setItem.mockRestore()
  })
})
