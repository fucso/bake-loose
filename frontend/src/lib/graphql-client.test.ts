import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'

import { BROWSER_ID_STORAGE_KEY } from './browser-id'
import { createFetchWithTimeout, createGraphqlClient } from './graphql-client'

const query = gql`
  query Ping {
    ping
  }
`

const stubFetch = () => {
  const fetchMock = vi.fn(async () => new Response(JSON.stringify({ data: { ping: 'pong' } })))
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

const sentHeaders = (fetchMock: ReturnType<typeof stubFetch>) => {
  const init = (fetchMock.mock.calls[0] as unknown[])[1] as RequestInit
  return new Headers(init.headers)
}

describe('createGraphqlClient', () => {
  afterEach(() => vi.restoreAllMocks())

  it('ログイン中は Authorization ヘッダーに ID トークンを付ける', async () => {
    const fetchMock = stubFetch()
    await createGraphqlClient(async () => 'id-token').query(query, {}).toPromise()

    expect(sentHeaders(fetchMock).get('Authorization')).toBe('Bearer id-token')
  })

  it('リクエストごとに最新のトークンを取得する', async () => {
    const fetchMock = stubFetch()
    const getIdToken = vi.fn().mockResolvedValueOnce('first').mockResolvedValueOnce('second')
    const client = createGraphqlClient(getIdToken)

    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()
    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()

    const auth = fetchMock.mock.calls.map((call) =>
      new Headers(((call as unknown[])[1] as RequestInit).headers).get('Authorization'),
    )
    expect(auth).toEqual(['Bearer first', 'Bearer second'])
  })

  it('未ログインなら Authorization ヘッダーを付けない', async () => {
    const fetchMock = stubFetch()
    await createGraphqlClient(async () => null).query(query, {}).toPromise()

    expect(sentHeaders(fetchMock).has('Authorization')).toBe(false)
  })
})

describe('ブラウザの識別子', () => {
  beforeEach(() => localStorage.clear())
  afterEach(() => vi.restoreAllMocks())

  const browserIdOf = (fetchMock: ReturnType<typeof stubFetch>, call: number) =>
    new Headers(((fetchMock.mock.calls[call] as unknown[])[1] as RequestInit).headers).get('X-Browser-Id')

  it('ログイン中も未ログインも、同じ識別子を X-Browser-Id で送る', async () => {
    const fetchMock = stubFetch()
    await createGraphqlClient(async () => 'id-token').query(query, {}).toPromise()
    await createGraphqlClient(async () => null).query(query, {}).toPromise()

    const sent = browserIdOf(fetchMock, 0)
    expect(sent).toBe(localStorage.getItem(BROWSER_ID_STORAGE_KEY))
    expect(browserIdOf(fetchMock, 1)).toBe(sent)
  })

  it('Client を作り直しても（ログアウト・ログイン・リロード）同じ識別子を送る', async () => {
    const fetchMock = stubFetch()
    await createGraphqlClient(async () => 'token-a').query(query, {}).toPromise()
    await createGraphqlClient(async () => 'token-b').query(query, {}).toPromise()

    expect(browserIdOf(fetchMock, 1)).toBe(browserIdOf(fetchMock, 0))
  })
})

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
