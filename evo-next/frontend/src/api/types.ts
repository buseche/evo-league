export interface Envelope<T> {
  ok: true
  data: T
}

// RFC 7807 problem details
export interface Problem {
  type: string
  title: string
  status: number
  detail?: string
}

export interface SessionUser {
  id: number
  name: string
  isAdmin: boolean
}

export interface RegisterResult {
  id: number
  name: string
  approved: boolean
}
