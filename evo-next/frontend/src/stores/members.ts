import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/members'
import type { Member, MemberCounts, MemberFilter, SanctionInput } from '@/api/adminTypes'

const PAGE_SIZE = 25
const messageOf = (e: unknown) => (e instanceof ApiError ? e.detail : 'Error inesperado')

export const useMembersStore = defineStore('members', () => {
  const filter = ref<MemberFilter>('pending')
  const query = ref('')
  const items = ref<Member[]>([])
  const nextCursor = ref<number | null>(null)
  const counts = ref<MemberCounts | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)
  // Invalidates in-flight list requests when the filter or search changes.
  let listToken = 0

  async function fetchPage(cursor: number | null): Promise<void> {
    const token = ++listToken
    loading.value = true
    error.value = null
    try {
      const page = await api.fetchMembers({ status: filter.value, q: query.value.trim() || undefined, cursor, limit: PAGE_SIZE })
      if (token !== listToken) return
      items.value = cursor === null ? page.items : [...items.value, ...page.items]
      nextCursor.value = page.nextCursor
    } catch (e) {
      if (token === listToken) error.value = messageOf(e)
    } finally {
      if (token === listToken) loading.value = false
    }
  }

  const load = () => fetchPage(null)
  const loadMore = () => (nextCursor.value === null ? Promise.resolve() : fetchPage(nextCursor.value))

  function setFilter(next: MemberFilter): Promise<void> {
    filter.value = next
    return load()
  }

  function setQuery(next: string): Promise<void> {
    query.value = next
    return load()
  }

  // Polled by the layout badge: a failed refresh keeps the previous value.
  async function loadCounts(): Promise<void> {
    try {
      counts.value = await api.fetchMemberCounts()
    } catch {
      // Badge data is best-effort.
    }
  }

  // The response is the source of truth: counts shift between statuses and the
  // row leaves the list when it no longer matches the active tab.
  function applyUpdated(previous: Member, updated: Member): void {
    if (previous.status !== updated.status && counts.value) {
      counts.value = {
        ...counts.value,
        [previous.status]: Math.max(0, counts.value[previous.status] - 1),
        [updated.status]: counts.value[updated.status] + 1,
      }
    }
    const matches = filter.value === 'all' || filter.value === updated.status
    items.value = matches
      ? items.value.map((m) => (m.id === updated.id ? updated : m))
      : items.value.filter((m) => m.id !== updated.id)
  }

  // Returns the error message, or null on success, so modals can show it inline.
  async function act(member: Member, task: () => Promise<Member | void>): Promise<string | null> {
    try {
      const updated = await task()
      if (updated) applyUpdated(member, updated)
      return null
    } catch (e) {
      return messageOf(e)
    }
  }

  const approve = (m: Member) => act(m, () => api.approveMember(m.id))
  const reject = (m: Member, reason: string) => act(m, () => api.rejectMember(m.id, reason))
  const ban = (m: Member, input: SanctionInput) => act(m, () => api.banMember(m.id, input))
  const unban = (m: Member) => act(m, () => api.unbanMember(m.id))
  const warn = (m: Member, input: SanctionInput) => act(m, () => api.warnMember(m.id, input))

  return { filter, query, items, nextCursor, counts, loading, error, load, loadMore, setFilter, setQuery, loadCounts, approve, reject, ban, unban, warn }
})
