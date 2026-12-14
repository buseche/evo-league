import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import AppFooter from '@/components/AppFooter.vue'

describe('AppFooter', () => {
  for (const guest of [false, true]) {
    it(`renders both credits as safe external links (guest=${guest})`, () => {
      const w = mount(AppFooter, { props: { guest } })
      expect(w.text()).toContain('Powered By Bucketcode')
      expect(w.text()).toContain('evo-League creado por IkeC')
      const bucket = w.find('[data-test="link-bucketcode"]')
      const ike = w.find('[data-test="link-ikec"]')
      expect(bucket.attributes()).toMatchObject({ href: 'https://www.bucketcode.net', target: '_blank', rel: 'noopener noreferrer' })
      expect(ike.attributes()).toMatchObject({ href: 'https://github.com/IkeC/evo-league', target: '_blank', rel: 'noopener noreferrer' })
      expect(bucket.text()).toBe('Bucketcode')
      expect(ike.text()).toBe('IkeC')
      expect(w.findAll('a')).toHaveLength(3)
      // football-logos.cc requires its credit wherever the emblems are shown.
      const credit = w.find('[data-test="link-emblems"]')
      expect(credit.attributes()).toMatchObject({ href: 'https://football-logos.cc', target: '_blank', rel: 'noopener noreferrer' })
      expect(w.text()).toContain('Emblemas: football-logos.cc')
    })
  }

  it('uses the AdminLTE footer class only in the admin variant', () => {
    expect(mount(AppFooter).classes()).toContain('main-footer')
    expect(mount(AppFooter, { props: { guest: true } }).classes()).not.toContain('main-footer')
  })
})
