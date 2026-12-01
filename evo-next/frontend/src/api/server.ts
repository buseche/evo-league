import { apiGet } from './client'
import type { ServerStatus } from './types'

export const fetchServerStatus = () => apiGet<ServerStatus>('/api/server/status')
