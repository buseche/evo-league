import { apiDelete, apiGet, apiPut } from './client'
import type { EmblemImportItem, EmblemImportSummary, EmblemProposal } from './types'

export const fetchEmblemProposals = (patchId: number) =>
  apiGet<EmblemProposal[]>(`/api/admin/patches/${patchId}/emblems/proposals`)
export const importEmblems = (patchId: number, items: EmblemImportItem[]) =>
  apiPut<EmblemImportSummary>(`/api/admin/patches/${patchId}/emblems`, { items })
export const deleteEmblem = (patchId: number, teamIndex: number) =>
  apiDelete<void>(`/api/admin/patches/${patchId}/emblems/${teamIndex}`)
