import { apiGet, apiPostRaw, apiPut } from './client'
import type { Guide, GuideImageResult } from './types'

export const fetchGuide = () => apiGet<Guide>('/api/guide')
export const updateGuide = (title: string, body: string) => apiPut<Guide>('/api/admin/guide', { title, body })
export const uploadGuideImage = (file: ArrayBuffer | Blob) => apiPostRaw<GuideImageResult>('/api/admin/guide/images', file)
