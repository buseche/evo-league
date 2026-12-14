import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/patches'
import type { PatchFormat, PatchImportParams, PatchPreview, PatchSummary, PatchTeam, PatchTeamRename } from '@/api/types'

export const usePatchesStore = defineStore('patches', () => {
  const list = ref<PatchSummary[]>([])
  const preview = ref<PatchPreview | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)
  const teamsByPatch = ref<Record<number, PatchTeam[]>>({})
  // Separate from `error` so a failed rename shows inline in the editor, not as the page banner.
  const teamError = ref<string | null>(null)
  const savingTeam = ref(false)

  // Returns false on failure so callers can keep form state; the message lands in `error`.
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

  const load = () =>
    run(async () => {
      const patches = await api.fetchPatches()
      list.value = Array.isArray(patches) ? patches : []
    })

  const runPreview = (file: ArrayBuffer | Blob, format: PatchFormat) =>
    run(async () => {
      preview.value = null
      preview.value = await api.previewPatch(file, format)
    })

  // Same-name imports replace server-side, so swap in place instead of duplicating the row.
  const importFile = (file: ArrayBuffer | Blob, params: PatchImportParams) =>
    run(async () => {
      const saved = await api.importPatch(file, params)
      list.value = [saved, ...list.value.filter((p) => p.id !== saved.id && p.name !== saved.name)]
    })

  const remove = (id: number) =>
    run(async () => {
      await api.deletePatch(id)
      list.value = list.value.filter((p) => p.id !== id)
      teamsByPatch.value = Object.fromEntries(Object.entries(teamsByPatch.value).filter(([k]) => Number(k) !== id))
    })

  async function loadTeams(patchId: number): Promise<boolean> {
    if (teamsByPatch.value[patchId]) return true
    return run(async () => {
      const teams = await api.fetchPatchTeams(patchId)
      teamsByPatch.value = { ...teamsByPatch.value, [patchId]: Array.isArray(teams) ? teams : [] }
    })
  }

  // Unlike loadTeams this ignores the cache: emblem imports change the rows server-side.
  async function refreshTeams(patchId: number): Promise<void> {
    try {
      const teams = await api.fetchPatchTeams(patchId)
      teamsByPatch.value = { ...teamsByPatch.value, [patchId]: Array.isArray(teams) ? teams : [] }
    } catch (e) {
      error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
    }
  }

  async function renameTeam(patchId: number, index: number, payload: PatchTeamRename): Promise<boolean> {
    savingTeam.value = true
    teamError.value = null
    try {
      const saved = await api.renamePatchTeam(patchId, index, payload)
      const rows = teamsByPatch.value[patchId] ?? []
      teamsByPatch.value = { ...teamsByPatch.value, [patchId]: rows.map((t) => (t.index === index ? saved : t)) }
      return true
    } catch (e) {
      teamError.value = e instanceof ApiError ? e.detail : 'Error inesperado'
      return false
    } finally {
      savingTeam.value = false
    }
  }

  const clearTeamError = () => {
    teamError.value = null
  }

  const clearPreview = () => {
    preview.value = null
  }

  return { list, preview, loading, error, teamsByPatch, teamError, savingTeam, load, loadTeams, refreshTeams, renameTeam, clearTeamError, runPreview, importFile, remove, clearPreview }
})
