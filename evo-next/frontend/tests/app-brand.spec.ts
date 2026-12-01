import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { nextTick } from 'vue'
import AppBrand from '@/components/AppBrand.vue'
import { useBrandingStore } from '@/stores/branding'

function mountBrand(props: { maxHeight?: number } = {}, logo: { hasLogo: boolean; version?: string } = { hasLogo: true, version: 'v1' }) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const store = useBrandingStore()
  store.siteName = 'Mi Liga'
  store.hasLogo = logo.hasLogo
  store.logoVersion = logo.version ?? null
  return { w: mount(AppBrand, { props, global: { plugins: [pinia] } }), store }
}

describe('AppBrand logo layout', () => {
  it('renders the logo in an in-flow wrapper without the floated AdminLTE class', () => {
    const { w } = mountBrand()
    const wrap = w.find('[data-test="brand-logo-wrap"]')
    expect(wrap.exists()).toBe(true)
    expect(wrap.find('[data-test="brand-logo"]').exists()).toBe(true)
    expect(w.find('.brand-image').exists()).toBe(false)
  })

  it('bounds the image by maxHeight and by the container width', () => {
    const { w } = mountBrand({ maxHeight: 60 })
    const style = (w.find('[data-test="brand-logo"]').element as HTMLImageElement).style
    expect(style.maxHeight).toBe('60px')
    expect(style.maxWidth).toBe('100%')
  })

  it('defaults to a 33px max height and keeps the alt text', () => {
    const { w } = mountBrand()
    const img = w.find('[data-test="brand-logo"]')
    expect((img.element as HTMLImageElement).style.maxHeight).toBe('33px')
    expect(img.attributes('alt')).toBe('Mi Liga')
  })

  it('falls back to the text brand when the image fails to load', async () => {
    const { w } = mountBrand()
    await w.find('[data-test="brand-logo"]').trigger('error')
    expect(w.find('[data-test="brand-logo"]').exists()).toBe(false)
    expect(w.find('[data-test="brand-logo-wrap"]').exists()).toBe(false)
    expect(w.find('[data-test="brand-text"]').text()).toBe('Mi Liga')
  })

  it('retries the logo when a new version is uploaded after a failure', async () => {
    const { w, store } = mountBrand()
    await w.find('[data-test="brand-logo"]').trigger('error')
    store.logoVersion = 'v2'
    await nextTick()
    expect(w.find('[data-test="brand-logo"]').attributes('src')).toBe('/api/branding/logo?v=v2')
  })

  it('keeps the plain text brand when there is no logo', () => {
    const { w } = mountBrand({}, { hasLogo: false })
    expect(w.find('[data-test="brand-logo-wrap"]').exists()).toBe(false)
    expect(w.find('[data-test="brand-text"]').classes()).toContain('font-weight-light')
  })
})
