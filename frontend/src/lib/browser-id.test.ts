import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { BROWSER_ID_STORAGE_KEY, getBrowserId } from './browser-id'

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

describe('getBrowserId', () => {
  beforeEach(() => localStorage.clear())
  afterEach(() => vi.restoreAllMocks())

  it('初回は UUID を作って localStorage に保存する', () => {
    const id = getBrowserId()

    expect(id).toMatch(UUID)
    expect(localStorage.getItem(BROWSER_ID_STORAGE_KEY)).toBe(id)
  })

  it('2回目以降は保存済みの値を返す（リロード後も同じ）', () => {
    localStorage.setItem(BROWSER_ID_STORAGE_KEY, 'saved-id')

    expect(getBrowserId()).toBe('saved-id')
    expect(getBrowserId()).toBe('saved-id')
  })

  it('localStorage が使えなくても、同じ値を返し続ける', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('denied')
    })
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('denied')
    })

    expect(getBrowserId()).toBe(getBrowserId())
  })

  it('crypto.randomUUID が使えない環境でも UUID を作る', () => {
    vi.stubGlobal('crypto', { getRandomValues: (a: Uint8Array) => crypto.getRandomValues(a) })

    expect(getBrowserId()).toMatch(UUID)
    vi.unstubAllGlobals()
  })
})
