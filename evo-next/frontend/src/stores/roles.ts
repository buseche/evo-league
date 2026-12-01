import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/roles'
import type { RoleAssignment, RolesCatalog } from '@/api/adminTypes'

const messageOf = (e: unknown) => (e instanceof ApiError ? e.detail : 'Error inesperado')

export const useRolesStore = defineStore('roles', () => {
  const catalog = ref<RolesCatalog | null>(null)
  const assignments = ref<RoleAssignment[]>([])
  const nextCursor = ref<number | null>(null)
  const query = ref('')
  const loading = ref(false)
  const error = ref<string | null>(null)
  const savingId = ref<number | null>(null)
  const rowErrors = ref<Record<number, string>>({})
  let listToken = 0

  async function loadCatalog(): Promise<void> {
    try {
      catalog.value = await api.fetchRoles()
    } catch (e) {
      error.value = messageOf(e)
    }
  }

  async function fetchPage(cursor: number | null): Promise<void> {
    const token = ++listToken
    loading.value = true
    try {
      const page = await api.fetchAssignments(query.value.trim(), cursor)
      if (token !== listToken) return
      assignments.value = cursor === null ? page.items : [...assignments.value, ...page.items]
      nextCursor.value = page.nextCursor
    } catch (e) {
      if (token === listToken) error.value = messageOf(e)
    } finally {
      if (token === listToken) loading.value = false
    }
  }

  const load = () => {
    error.value = null
    return fetchPage(null)
  }
  const loadMore = () => (nextCursor.value === null ? Promise.resolve() : fetchPage(nextCursor.value))
  const search = (q: string) => {
    query.value = q
    return load()
  }

  async function save(playerId: number, roles: string[]): Promise<boolean> {
    savingId.value = playerId
    rowErrors.value = Object.fromEntries(Object.entries(rowErrors.value).filter(([id]) => Number(id) !== playerId))
    try {
      const saved = await api.saveAssignment(playerId, roles)
      assignments.value = assignments.value.map((a) => (a.playerId === playerId ? saved : a))
      return true
    } catch (e) {
      rowErrors.value = { ...rowErrors.value, [playerId]: messageOf(e) }
      return false
    } finally {
      savingId.value = null
    }
  }

  return { catalog, assignments, nextCursor, query, loading, error, savingId, rowErrors, loadCatalog, load, loadMore, search, save }
})
