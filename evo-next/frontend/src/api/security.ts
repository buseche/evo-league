import { apiGet, apiPost } from './client'
import type { SecurityStatus } from './types'

export const fetchSecurityStatus = () => apiGet<SecurityStatus>('/api/admin/security')

export const disableDefaultAdmin = () =>
  apiPost<{ defaultAdminActive: false }>('/api/admin/security/disable-default-admin')
