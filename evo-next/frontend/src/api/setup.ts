import { apiGet, apiPost } from './client'
import type { SessionUser, SetupChecks, SetupCompletePayload } from './types'

export const fetchSetupStatus = () => apiGet<{ required: boolean }>('/api/setup/status')

export const verifySetupToken = (token: string) => apiPost<{ ok: true }>('/api/setup/verify', { token })

export const fetchSetupChecks = (token: string) => apiGet<SetupChecks>('/api/setup/checks', { 'X-Setup-Token': token })

export const completeSetup = (payload: SetupCompletePayload) => apiPost<SessionUser>('/api/setup/complete', payload)
