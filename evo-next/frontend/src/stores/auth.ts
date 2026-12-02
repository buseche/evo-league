import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError, apiGet, apiPost, setUnauthorizedHandler } from '@/api/client'
import type { RegisterResult, SessionUser } from '@/api/types'
import { useProfileStore } from '@/stores/profile'
import { PERMISSIONS, type Permission } from '@/utils/permissions'

export interface RegisterPayload {
  name: string
  password: string
  serial: string
  email?: string
}

export const useAuthStore = defineStore('auth', () => {
  const user = ref<SessionUser | null>(null)
  const loaded = ref(false)

  // An expired session mid-use must drop local state so guards redirect to login.
  const clearSession = (): void => {
    user.value = null
    useProfileStore().reset()
  }
  setUnauthorizedHandler(clearSession)

  const permissions = computed(() => new Set(user.value?.permissions ?? []))
  const can = (permission: Permission): boolean => permissions.value.has(permission)
  // Any-of semantics: a route or entry listing several permissions opens with one of them.
  const canAny = (required: Permission | Permission[]): boolean =>
    (Array.isArray(required) ? required : [required]).some(can)
  const hasAnyAdminPermission = computed(() => PERMISSIONS.some(can))

  async function fetchMe(): Promise<void> {
    try {
      user.value = await apiGet<SessionUser>('/api/auth/me')
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 401)) throw e
      clearSession()
    } finally {
      loaded.value = true
    }
  }

  async function login(name: string, password: string): Promise<void> {
    user.value = await apiPost<SessionUser>('/api/auth/login', { name, password })
    loaded.value = true
  }

  async function register(payload: RegisterPayload): Promise<RegisterResult> {
    // The session cookie is only set for approved accounts, so /me (not the register
    // response) decides whether user is populated; pending accounts stay null.
    const result = await apiPost<RegisterResult>('/api/auth/register', payload)
    await fetchMe()
    return result
  }

  async function logout(): Promise<void> {
    await apiPost('/api/auth/logout')
    clearSession()
  }

  return { user, loaded, permissions, can, canAny, hasAnyAdminPermission, fetchMe, login, register, logout }
})
