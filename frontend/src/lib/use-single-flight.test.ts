import { act, renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import { useSingleFlight } from './use-single-flight'

describe('useSingleFlight', () => {
  it('実行中に呼ばれた処理は破棄し、完了後は再び実行できる', async () => {
    const { result } = renderHook(() => useSingleFlight())
    let release: () => void = () => {}
    const calls: string[] = []

    let first: Promise<string | undefined> = Promise.resolve(undefined)
    let second: Promise<string | undefined> = Promise.resolve(undefined)
    act(() => {
      first = result.current(
        () =>
          new Promise<string>((resolve) => {
            calls.push('first')
            release = () => resolve('first')
          }),
      )
      second = result.current(async () => {
        calls.push('second')
        return 'second'
      })
    })

    expect(await second).toBeUndefined()
    release()
    expect(await first).toBe('first')
    expect(calls).toEqual(['first'])

    expect(await result.current(async () => 'third')).toBe('third')
  })

  it('処理が失敗しても次の実行を止めない', async () => {
    const { result } = renderHook(() => useSingleFlight())

    await expect(
      result.current(async () => {
        throw new Error('failed')
      }),
    ).rejects.toThrow('failed')

    expect(await result.current(async () => 'ok')).toBe('ok')
  })
})
