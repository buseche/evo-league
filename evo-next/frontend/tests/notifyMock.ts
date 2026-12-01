import { vi } from 'vitest'

// Shared double for useNotify. Use in a spec with:
//   vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())
export const notify = {
  confirm: vi.fn<(o: unknown) => Promise<boolean>>(),
  success: vi.fn<(m: string) => Promise<void>>(),
  error: vi.fn<(m: string) => Promise<void>>(),
  info: vi.fn<(m: string) => Promise<void>>(),
}

export const notifyModule = () => ({ useNotify: () => notify })

export function resetNotify(): void {
  notify.confirm.mockReset().mockResolvedValue(true)
  notify.success.mockReset().mockResolvedValue()
  notify.error.mockReset().mockResolvedValue()
  notify.info.mockReset().mockResolvedValue()
}
