import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/profiles'
import type { OwnerProfile, ProfileUpdate, PublicProfile, SerialChange, TeamPick } from '@/api/profileTypes'

const messageOf = (e: unknown): string => (e instanceof ApiError ? e.detail : 'Error inesperado')

export const useProfileStore = defineStore('profile', () => {
  const publicProfile = ref<PublicProfile | null>(null)
  const notFound = ref(false)
  const me = ref<OwnerProfile | null>(null)
  const countries = ref<string[]>([])
  const teams = ref<TeamPick[]>([])
  const loading = ref(false)
  const saving = ref(false)
  const avatarBusy = ref(false)
  const error = ref<string | null>(null)
  // Kept apart from `error` so a 422 renders next to the form instead of replacing the page.
  const saveError = ref<string | null>(null)
  const avatarError = ref<string | null>(null)
  const serialBusy = ref(false)
  const serialError = ref<string | null>(null)

  // Navigating between players can interleave requests; only the latest id may write state.
  let requestedId: number | null = null

  async function loadPublic(id: number): Promise<void> {
    requestedId = id
    loading.value = true
    error.value = null
    notFound.value = false
    publicProfile.value = null
    try {
      const profile = await api.fetchPublicProfile(id)
      if (requestedId === id) publicProfile.value = profile
    } catch (e) {
      if (requestedId !== id) return
      if (e instanceof ApiError && e.status === 404) notFound.value = true
      else error.value = messageOf(e)
    } finally {
      if (requestedId === id) loading.value = false
    }
  }

  async function loadMe(): Promise<boolean> {
    loading.value = true
    error.value = null
    saveError.value = null
    avatarError.value = null
    me.value = null
    try {
      const [profile, list] = await Promise.all([api.fetchMyProfile(), api.fetchCountries()])
      me.value = profile
      countries.value = Array.isArray(list) ? list : []
      return true
    } catch (e) {
      error.value = messageOf(e)
      return false
    } finally {
      loading.value = false
    }
  }

  // Called on logout and 401 so the next member never sees the previous one's data.
  function reset(): void {
    requestedId = null
    publicProfile.value = null
    notFound.value = false
    me.value = null
    countries.value = []
    teams.value = []
    loading.value = false
    saving.value = false
    avatarBusy.value = false
    serialBusy.value = false
    error.value = null
    saveError.value = null
    avatarError.value = null
    serialError.value = null
  }

  // Quiet on failure: without the list the selects still show the current picks.
  async function loadTeams(): Promise<void> {
    try {
      const list = await api.fetchTeams()
      teams.value = Array.isArray(list) ? list : []
    } catch {
      teams.value = []
    }
  }

  async function save(body: ProfileUpdate): Promise<boolean> {
    saving.value = true
    saveError.value = null
    try {
      me.value = await api.updateMyProfile(body)
      return true
    } catch (e) {
      saveError.value = messageOf(e)
      return false
    } finally {
      saving.value = false
    }
  }

  async function changeAvatar(task: () => Promise<string | null>): Promise<boolean> {
    avatarBusy.value = true
    avatarError.value = null
    try {
      const avatarUrl = await task()
      if (me.value) me.value = { ...me.value, avatarUrl }
      return true
    } catch (e) {
      avatarError.value = messageOf(e)
      return false
    } finally {
      avatarBusy.value = false
    }
  }

  async function changeSerial(body: SerialChange): Promise<boolean> {
    serialBusy.value = true
    serialError.value = null
    try {
      me.value = await api.changeSerial(body)
      return true
    } catch (e) {
      serialError.value = messageOf(e)
      return false
    } finally {
      serialBusy.value = false
    }
  }

  // The server returns a versioned url, so the browser refetches instead of showing the old image.
  const uploadAvatar = (file: Blob) => changeAvatar(async () => (await api.uploadAvatar(file)).avatarUrl)
  const removeAvatar = () => changeAvatar(async () => {
    await api.deleteAvatar()
    return null
  })

  return { publicProfile, notFound, me, countries, teams, loading, saving, avatarBusy, serialBusy, error, saveError, avatarError, serialError, loadPublic, loadMe, loadTeams, reset, save, changeSerial, uploadAvatar, removeAvatar }
})
