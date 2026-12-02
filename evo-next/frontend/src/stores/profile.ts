import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/profiles'
import { fetchPatchTeams, fetchPatches } from '@/api/patches'
import type { OwnerProfile, ProfileUpdate, PublicProfile } from '@/api/profileTypes'
import type { PatchTeam } from '@/api/types'

const messageOf = (e: unknown): string => (e instanceof ApiError ? e.detail : 'Error inesperado')

export const useProfileStore = defineStore('profile', () => {
  const publicProfile = ref<PublicProfile | null>(null)
  const notFound = ref(false)
  const me = ref<OwnerProfile | null>(null)
  const countries = ref<string[]>([])
  const teams = ref<PatchTeam[]>([])
  const loading = ref(false)
  const saving = ref(false)
  const avatarBusy = ref(false)
  const error = ref<string | null>(null)
  // Kept apart from `error` so a 422 renders next to the form instead of replacing the page.
  const saveError = ref<string | null>(null)
  const avatarError = ref<string | null>(null)

  async function loadPublic(id: number): Promise<void> {
    loading.value = true
    error.value = null
    notFound.value = false
    publicProfile.value = null
    try {
      publicProfile.value = await api.fetchPublicProfile(id)
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) notFound.value = true
      else error.value = messageOf(e)
    } finally {
      loading.value = false
    }
  }

  async function loadMe(): Promise<boolean> {
    loading.value = true
    error.value = null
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

  // Team names come from the admin patches API; callers without access just keep the current picks.
  async function loadTeams(): Promise<void> {
    try {
      const patches = await fetchPatches()
      const newest = (Array.isArray(patches) ? patches : []).reduce<number | null>((max, p) => (max === null || p.id > max ? p.id : max), null)
      if (newest === null) return
      const list = await fetchPatchTeams(newest)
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

  // The server returns a versioned url, so the browser refetches instead of showing the old image.
  const uploadAvatar = (file: Blob) => changeAvatar(async () => (await api.uploadAvatar(file)).avatarUrl)
  const removeAvatar = () => changeAvatar(async () => {
    await api.deleteAvatar()
    return null
  })

  return { publicProfile, notFound, me, countries, teams, loading, saving, avatarBusy, error, saveError, avatarError, loadPublic, loadMe, loadTeams, save, uploadAvatar, removeAvatar }
})
