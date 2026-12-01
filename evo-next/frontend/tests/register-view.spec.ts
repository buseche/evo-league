import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory } from 'vue-router'
import { createAppRouter } from '@/router'
import RegisterView from '@/views/RegisterView.vue'

async function mountView() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createAppRouter(createMemoryHistory())
  // Resolve the guard's setup-status and session lookups first so later assertions only see form traffic.
  fetchMock.mockResolvedValueOnce(new Response(JSON.stringify({ ok: true, data: { required: false } }), { status: 200 }))
  fetchMock.mockResolvedValueOnce(
    new Response(JSON.stringify({ type: 'x', title: 'Unauthorized', status: 401 }), {
      status: 401,
      headers: { 'Content-Type': 'application/problem+json' },
    }),
  )
  await router.push('/register')
  fetchMock.mockReset()
  return mount(RegisterView, { global: { plugins: [pinia, router] } })
}

async function fill(wrapper: Awaited<ReturnType<typeof mountView>>, v: Record<string, string>) {
  for (const [id, value] of Object.entries(v)) await wrapper.get(`#${id}`).setValue(value)
}

const good = {
  name: 'ike',
  password: 'secret123',
  confirm: 'secret123',
  serial: 'ABCD-1234-EFGH-5678-IJKL',
}

let fetchMock: ReturnType<typeof vi.fn>
beforeEach(() => {
  fetchMock = vi.fn()
  vi.stubGlobal('fetch', fetchMock)
})

describe('RegisterView', () => {
  it('shows an error and sends nothing when passwords differ', async () => {
    const w = await mountView()
    await fill(w, { ...good, confirm: 'other-pass' })
    await w.get('form').trigger('submit')
    expect(w.text()).toContain('Las contraseñas no coinciden')
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('blocks an empty password but accepts a short one like pes2006', async () => {
    const w = await mountView()
    await fill(w, { ...good, password: '', confirm: '' })
    await w.get('form').trigger('submit')
    expect(w.text()).toContain('Ingresa una contraseña')
    expect(fetchMock).not.toHaveBeenCalled()

    fetchMock.mockResolvedValue(
      new Response(JSON.stringify({ ok: true, data: { id: 2, name: 'ike', approved: false } }), {
        status: 201,
        headers: { 'Content-Type': 'application/json' },
      }),
    )
    await fill(w, { password: 'pes2006', confirm: 'pes2006' })
    await w.get('form').trigger('submit')
    await flushPromises()
    const body = JSON.parse((fetchMock.mock.calls[0]?.[1] as RequestInit).body as string)
    expect(body.password).toBe('pes2006')
  })

  it('hints that the password is the same one used in PES6', async () => {
    const w = await mountView()
    expect(w.text()).toContain('Es la misma clave que usas en PES6 (Usuario-clave).')
  })

  it('shows an error and sends nothing for a bad serial', async () => {
    const w = await mountView()
    await fill(w, { ...good, serial: 'ABCD-1234' })
    await w.get('form').trigger('submit')
    expect(w.text()).toContain('serial')
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('posts a normalized serial and shows ApiError detail on failure', async () => {
    const w = await mountView()
    await fill(w, good)
    fetchMock.mockResolvedValue(
      new Response(
        JSON.stringify({ type: 'x', title: 'Conflict', status: 409, detail: 'El nombre ya existe' }),
        { status: 409, headers: { 'Content-Type': 'application/problem+json' } },
      ),
    )
    await w.get('form').trigger('submit')
    await flushPromises()
    const body = JSON.parse((fetchMock.mock.calls[0]?.[1] as RequestInit).body as string)
    expect(body.serial).toBe('ABCD1234EFGH5678IJKL')
    expect(body.email).toBeUndefined()
    expect(w.text()).toContain('El nombre ya existe')
  })

  it('shows the pending-approval notice and does not redirect', async () => {
    const w = await mountView()
    const router = w.vm.$router
    await fill(w, good)
    fetchMock
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true, data: { id: 2, name: 'ike', approved: false } }), {
          status: 201,
          headers: { 'Content-Type': 'application/json' },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ type: 'x', title: 'Unauthorized', status: 401 }), {
          status: 401,
          headers: { 'Content-Type': 'application/problem+json' },
        }),
      )
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(w.text()).toContain(
      'Cuenta creada. Queda pendiente de aprobacion por un administrador.',
    )
    expect(w.find('a[href="/login"]').exists()).toBe(true)
    expect(router.currentRoute.value.path).toBe('/register')
  })
})
