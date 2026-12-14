import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/emblems'
import type { EmblemImportItem, EmblemImportResult, EmblemProposal } from '@/api/types'
import { chunk, IMPORT_CHUNK } from '@/utils/emblem'
import { usePatchesStore } from './patches'

const messageOf = (e: unknown): string => (e instanceof ApiError ? e.detail : 'Error inesperado')

export const useEmblemsStore = defineStore('emblems', () => {
  const proposals = ref<EmblemProposal[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)
  const importing = ref(false)
  const progress = ref({ done: 0, total: 0 })
  const results = ref<EmblemImportResult[]>([])

  async function loadProposals(patchId: number): Promise<boolean> {
    loading.value = true
    error.value = null
    proposals.value = []
    try {
      const rows = await api.fetchEmblemProposals(patchId)
      proposals.value = Array.isArray(rows) ? rows : []
      return true
    } catch (e) {
      error.value = messageOf(e)
      return false
    } finally {
      loading.value = false
    }
  }

  // Sequential chunks: the backend downloads one by one, so this keeps each request short and
  // gives the UI real progress. A failed chunk marks its items and the import stops there.
  async function importItems(patchId: number, items: EmblemImportItem[]): Promise<void> {
    importing.value = true
    error.value = null
    results.value = []
    progress.value = { done: 0, total: items.length }
    try {
      for (const part of chunk(items, IMPORT_CHUNK)) {
        try {
          const summary = await api.importEmblems(patchId, part)
          results.value = [...results.value, ...summary.results]
        } catch (e) {
          error.value = messageOf(e)
          results.value = [...results.value, ...part.map((i) => ({ teamIndex: i.teamIndex, stored: false, reason: 'network' }))]
          break
        }
        progress.value = { done: progress.value.done + part.length, total: items.length }
      }
    } finally {
      importing.value = false
      await usePatchesStore().refreshTeams(patchId)
    }
  }

  async function remove(patchId: number, teamIndex: number): Promise<boolean> {
    error.value = null
    try {
      await api.deleteEmblem(patchId, teamIndex)
      await usePatchesStore().refreshTeams(patchId)
      return true
    } catch (e) {
      error.value = messageOf(e)
      return false
    }
  }

  const reset = () => {
    proposals.value = []
    results.value = []
    error.value = null
    progress.value = { done: 0, total: 0 }
  }

  return { proposals, loading, error, importing, progress, results, loadProposals, importItems, remove, reset }
})
