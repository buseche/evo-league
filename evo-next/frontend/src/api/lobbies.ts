import { apiDelete, apiGet, apiPost, apiPut } from './client'
import type { LobbiesState, Lobby, LobbyInput, RestartResult } from './types'

export const fetchLobbies = () => apiGet<LobbiesState>('/api/admin/lobbies')
export const createLobby = (body: LobbyInput) => apiPost<Lobby>('/api/admin/lobbies', body)
export const updateLobby = (id: number, body: LobbyInput) => apiPut<Lobby>(`/api/admin/lobbies/${id}`, body)
export const deleteLobby = (id: number) => apiDelete<void>(`/api/admin/lobbies/${id}`)
export const reorderLobbies = (ids: number[]) => apiPut<{ lobbies: Lobby[] }>('/api/admin/lobbies/order', { ids })
export const importRunningLobbies = () => apiPost<{ lobbies: Lobby[] }>('/api/admin/lobbies/import-running')
export const restartServer = () => apiPost<RestartResult>('/api/admin/server/restart', { confirm: true })
