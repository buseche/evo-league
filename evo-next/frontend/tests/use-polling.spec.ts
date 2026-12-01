import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { mount } from '@vue/test-utils'
import { usePolling } from '@/composables/usePolling'

let hidden = false

function setHidden(value: boolean): void {
  hidden = value
  document.dispatchEvent(new Event('visibilitychange'))
}

beforeEach(() => {
  hidden = false
  vi.useFakeTimers()
  vi.spyOn(document, 'hidden', 'get').mockImplementation(() => hidden)
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('usePolling', () => {
  it('runs immediately and then on every interval', async () => {
    const task = vi.fn().mockResolvedValue(undefined)
    const p = usePolling(task, 1000)
    p.start()
    expect(task).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(3000)
    expect(task).toHaveBeenCalledTimes(4)
    p.stop()
  })

  it('defaults to 30 seconds', async () => {
    const task = vi.fn().mockResolvedValue(undefined)
    const p = usePolling(task)
    p.start()
    await vi.advanceTimersByTimeAsync(29_999)
    expect(task).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(task).toHaveBeenCalledTimes(2)
    p.stop()
  })

  it('stop halts further calls', async () => {
    const task = vi.fn().mockResolvedValue(undefined)
    const p = usePolling(task, 1000)
    p.start()
    p.stop()
    await vi.advanceTimersByTimeAsync(5000)
    expect(task).toHaveBeenCalledTimes(1)
  })

  it('pauses while hidden and refreshes immediately when visible again', async () => {
    const task = vi.fn().mockResolvedValue(undefined)
    const p = usePolling(task, 1000)
    p.start()
    setHidden(true)
    await vi.advanceTimersByTimeAsync(5000)
    expect(task).toHaveBeenCalledTimes(1)
    setHidden(false)
    expect(task).toHaveBeenCalledTimes(2)
    p.stop()
  })

  it('does not start a request while the previous one is pending', async () => {
    let release: () => void = () => {}
    const task = vi.fn().mockImplementation(() => new Promise<void>((r) => (release = r)))
    const p = usePolling(task, 1000)
    p.start()
    await vi.advanceTimersByTimeAsync(3000)
    expect(task).toHaveBeenCalledTimes(1)
    release()
    await vi.advanceTimersByTimeAsync(1000)
    expect(task).toHaveBeenCalledTimes(2)
    p.stop()
  })

  it('keeps polling after a task rejects', async () => {
    const task = vi.fn().mockRejectedValueOnce(new Error('x')).mockResolvedValue(undefined)
    const p = usePolling(async () => {
      try {
        await task()
      } catch {
        // Task errors are the caller's concern; the loop must survive them.
      }
    }, 1000)
    p.start()
    await vi.advanceTimersByTimeAsync(1000)
    expect(task).toHaveBeenCalledTimes(2)
    p.stop()
  })

  it('clears the timer when the component unmounts', async () => {
    const task = vi.fn().mockResolvedValue(undefined)
    const C = defineComponent({
      setup() {
        usePolling(task, 1000).start()
        return () => h('div')
      },
    })
    const w = mount(C)
    w.unmount()
    await vi.advanceTimersByTimeAsync(5000)
    expect(task).toHaveBeenCalledTimes(1)
    setHidden(false)
    expect(task).toHaveBeenCalledTimes(1)
  })
})
