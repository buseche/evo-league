import { beforeEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import OnlineBadge from '@/components/OnlineBadge.vue'
import { useServerStatusStore } from '@/stores/serverStatus'
import { serverStatusFixture } from './fixtures'

function mountBadge() {
  const pinia = createPinia()
  setActivePinia(pinia)
  return { w: mount(OnlineBadge, { global: { plugins: [pinia] } }), store: useServerStatusStore() }
}

beforeEach(() => setActivePinia(createPinia()))

describe('OnlineBadge', () => {
  it('shows nothing before the first fetch', () => {
    const { w } = mountBadge()
    expect(w.find('[data-test="online-badge"]').exists()).toBe(false)
  })

  it('shows the count with a green dot and an approximate tooltip', async () => {
    const { w, store } = mountBadge()
    store.status = serverStatusFixture
    await w.vm.$nextTick()
    expect(w.find('[data-test="online-count"]').text()).toBe('12 online')
    expect(w.find('[data-test="online-dot"]').classes()).toContain('text-success')
    expect(w.find('[data-test="online-badge"]').attributes('title')).toContain('aproximado')
    expect(w.find('[data-test="maintenance-badge"]').exists()).toBe(false)
  })

  it('shows the maintenance badge', async () => {
    const { w, store } = mountBadge()
    store.status = { ...serverStatusFixture, maintenance: true }
    await w.vm.$nextTick()
    expect(w.find('[data-test="maintenance-badge"]').text()).toBe('Mantenimiento')
  })

  it('shows grey badge with warning icon on error, keeping the last count', async () => {
    const { w, store } = mountBadge()
    store.status = serverStatusFixture
    store.error = true
    await w.vm.$nextTick()
    expect(w.find('[data-test="online-badge"]').classes()).toContain('badge-secondary')
    expect(w.find('[data-test="online-error"]').exists()).toBe(true)
    expect(w.find('[data-test="online-dot"]').exists()).toBe(false)
    expect(w.find('[data-test="online-count"]').text()).toBe('12 online')
  })

  it('shows the error state even without a previous value', async () => {
    const { w, store } = mountBadge()
    store.error = true
    await w.vm.$nextTick()
    expect(w.find('[data-test="online-error"]').exists()).toBe(true)
  })
})
