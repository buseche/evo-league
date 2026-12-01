import { apiDelete, apiGet, apiPostRaw, apiPut } from './client'
import type { PatchFormat, PatchImportParams, PatchPreview, PatchSummary, PatchTeam, PatchTeamRename } from './types'

export const fetchPatches = () => apiGet<PatchSummary[]>('/api/admin/patches')
export const fetchPatchTeams = (id: number) => apiGet<PatchTeam[]>(`/api/admin/patches/${id}/teams`)
export const renamePatchTeam = (id: number, index: number, body: PatchTeamRename) =>
  apiPut<PatchTeam>(`/api/admin/patches/${id}/teams/${index}`, body)
export const deletePatch = (id: number) => apiDelete<void>(`/api/admin/patches/${id}`)

export const previewPatch = (file: ArrayBuffer | Blob, format: PatchFormat) =>
  apiPostRaw<PatchPreview>('/api/admin/patches/preview', file, { format })

export const importPatch = (file: ArrayBuffer | Blob, p: PatchImportParams) =>
  apiPostRaw<PatchSummary>('/api/admin/patches', file, { format: p.format, name: p.name, sixPatchHash: p.sixPatchHash })
