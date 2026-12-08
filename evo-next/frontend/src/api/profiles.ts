import { apiDelete, apiGet, apiPut, apiPutRaw } from './client'
import type { AvatarState, OwnerProfile, ProfileUpdate, PublicProfile, SerialChange, TeamPick } from './profileTypes'

export const fetchCountries = () => apiGet<string[]>('/api/countries')
export const fetchTeams = () => apiGet<TeamPick[]>('/api/teams')
export const fetchPublicProfile = (id: number) => apiGet<PublicProfile>(`/api/players/${id}`)
export const fetchMyProfile = () => apiGet<OwnerProfile>('/api/me/profile')
export const updateMyProfile = (body: ProfileUpdate) => apiPut<OwnerProfile>('/api/me/profile', body)
export const uploadAvatar = (file: Blob) => apiPutRaw<AvatarState>('/api/me/avatar', file)
export const deleteAvatar = () => apiDelete<void>('/api/me/avatar')
export const changeSerial = (body: SerialChange) => apiPut<OwnerProfile>('/api/me/serial', body)
