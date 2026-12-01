import { getCurrentInstance, onBeforeUnmount } from 'vue'

const DEFAULT_INTERVAL_MS = 30_000

// Polls only while the tab is visible: hidden tabs skip ticks and a return to
// visible refreshes at once instead of waiting for the next interval.
export function usePolling(task: () => Promise<unknown>, intervalMs = DEFAULT_INTERVAL_MS) {
  let timer: ReturnType<typeof setInterval> | null = null
  let inFlight = false

  async function tick(): Promise<void> {
    if (inFlight || document.hidden) return
    inFlight = true
    try {
      await task()
    } finally {
      inFlight = false
    }
  }

  function onVisibility(): void {
    if (!document.hidden) void tick()
  }

  function start(): void {
    if (timer !== null) return
    void tick()
    timer = setInterval(() => void tick(), intervalMs)
    document.addEventListener('visibilitychange', onVisibility)
  }

  function stop(): void {
    if (timer !== null) clearInterval(timer)
    timer = null
    document.removeEventListener('visibilitychange', onVisibility)
  }

  if (getCurrentInstance()) onBeforeUnmount(stop)

  return { start, stop }
}
