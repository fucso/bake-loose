import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { createFetchWithTimeout } from './graphql-client'

const hangingFetch = (): { fetch: typeof fetch; signals: AbortSignal[] } => {
  const signals: AbortSignal[] = []
  const hanging: typeof fetch = (_input, init) =>
    new Promise<Response>((_resolve, reject) => {
      const signal = init?.signal as AbortSignal
      signals.push(signal)
      signal.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')))
    })
  return { fetch: hanging, signals }
}

describe('createFetchWithTimeout', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('指定時間内に応答が無いと、AbortError 以外のエラーで reject し、リクエストを中断する', async () => {
    const { fetch: base, signals } = hangingFetch()
    const request = createFetchWithTimeout(15_000, base)('http://mock.test/graphql')
    const assertion = expect(request).rejects.toThrow('timed out after 15000ms')

    await vi.advanceTimersByTimeAsync(15_000)

    await assertion
    expect(signals[0].aborted).toBe(true)
    await expect(request).rejects.not.toMatchObject({ name: 'AbortError' })
  })

  it('指定時間より前は reject しない', async () => {
    const { fetch: base, signals } = hangingFetch()
    const onSettled = vi.fn()
    createFetchWithTimeout(15_000, base)('http://mock.test/graphql').then(onSettled, onSettled)

    await vi.advanceTimersByTimeAsync(14_999)

    expect(onSettled).not.toHaveBeenCalled()
    expect(signals[0].aborted).toBe(false)
  })

  it('時間内に応答があればそのレスポンスを返し、タイマーを残さない', async () => {
    const response = new Response('{}')
    const base: typeof fetch = () => Promise.resolve(response)

    await expect(createFetchWithTimeout(15_000, base)('http://mock.test/graphql')).resolves.toBe(
      response,
    )
    expect(vi.getTimerCount()).toBe(0)
  })

  it('呼び出し側の signal が中断されたらリクエストも中断する', async () => {
    const { fetch: base, signals } = hangingFetch()
    const caller = new AbortController()
    const request = createFetchWithTimeout(15_000, base)('http://mock.test/graphql', {
      signal: caller.signal,
    })

    caller.abort()

    await expect(request).rejects.toMatchObject({ name: 'AbortError' })
    expect(signals[0].aborted).toBe(true)
  })
})
