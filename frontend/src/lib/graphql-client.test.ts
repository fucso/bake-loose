import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'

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

describe('createGraphqlClient のタイムアウト', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  const upload = gql`
    mutation Upload($image: Upload!) {
      upload(image: $image)
    }
  `

  const send = (variables: { image?: File }) => {
    const { fetch: base, signals } = hangingFetch()
    vi.stubGlobal('fetch', base)
    const client = createGraphqlClient(async () => null)
    const onResult = vi.fn()
    const operation = variables.image ? client.mutation(upload, variables) : client.query(query, {})
    operation.toPromise().then(onResult)
    return { signals, onResult }
  }

  it('通常のリクエストは 15 秒で打ち切る', async () => {
    const { signals, onResult } = send({})

    await vi.advanceTimersByTimeAsync(15_000)

    expect(signals[0].aborted).toBe(true)
    expect(onResult.mock.calls[0][0].error.message).toContain('timed out after 15000ms')
  })

  it('ファイルの送信は 15 秒を超えても待ち、120 秒で打ち切る', async () => {
    const { signals, onResult } = send({ image: new File(['x'], 'image.jpg', { type: 'image/jpeg' }) })

    await vi.advanceTimersByTimeAsync(119_999)
    expect(signals[0].aborted).toBe(false)

    await vi.advanceTimersByTimeAsync(1)
    expect(signals[0].aborted).toBe(true)
    expect(onResult.mock.calls[0][0].error.message).toContain('timed out after 120000ms')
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
