import { apiDelete, apiGet, apiPut, apiPutRaw } from './client'
import type { Branding, LogoUploadResult } from './types'

export const fetchBranding = () => apiGet<Branding>('/api/branding')
export const uploadLogo = (file: ArrayBuffer | Blob) => apiPutRaw<LogoUploadResult>('/api/admin/branding/logo', file)
export const deleteLogo = () => apiDelete<void>('/api/admin/branding/logo')
export const updateSiteName = (siteName: string) => apiPut<Branding>('/api/admin/branding', { siteName })
