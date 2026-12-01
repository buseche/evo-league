import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/branding'
import type { Branding } from '@/api/types'

export const DEFAULT_SITE_NAME = 'evo-League'

export const useBrandingStore = defineStore('branding', () => {
  const siteName = ref(DEFAULT_SITE_NAME)
  const hasLogo = ref(false)
  const logoVersion = ref<string | null>(null)
  const loaded = ref(false)
  const loading = ref(false)
  const error = ref<string | null>(null)

  // The version is the cache buster: a new upload changes it, so browsers refetch the image.
  const logoUrl = computed(() =>
    hasLogo.value ? `/api/branding/logo?v=${encodeURIComponent(logoVersion.value ?? '')}` : null,
  )

  function apply(b: Branding): void {
    siteName.value = b.siteName
    hasLogo.value = b.hasLogo
    logoVersion.value = b.logoVersion
  }

  // Failures keep the defaults: branding must never block the login page.
  async function load(): Promise<void> {
    loading.value = true
    try {
      apply(await api.fetchBranding())
    } catch {
      // keep current values
    } finally {
      loaded.value = true
      loading.value = false
    }
  }

  // Returns false on failure so views can keep their form state; message lands in `error`.
  async function run(task: () => Promise<void>): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await task()
      return true
    } catch (e) {
      error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
      return false
    } finally {
      loading.value = false
    }
  }

  const uploadLogo = (file: Blob) =>
    run(async () => {
      const res = await api.uploadLogo(file)
      hasLogo.value = res.hasLogo
      logoVersion.value = res.logoVersion
    })

  const removeLogo = () =>
    run(async () => {
      await api.deleteLogo()
      hasLogo.value = false
      logoVersion.value = null
    })

  const saveSiteName = (name: string) =>
    run(async () => {
      apply(await api.updateSiteName(name))
    })

  return { siteName, hasLogo, logoVersion, loaded, loading, error, logoUrl, load, uploadLogo, removeLogo, saveSiteName }
})
