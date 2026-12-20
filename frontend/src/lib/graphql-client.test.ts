import { afterEach, describe, expect, it, vi } from 'vitest'

import { createGraphqlClient } from './graphql-client'

const stubFetch = () => {
  const fetchMock = vi.fn(async () =>
    new Response(JSON.stringify({ data: { __typename: 'Query' } }), {
      headers: { 'content-type': 'application/json' },
    }),
  )
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

type FetchCall = [string, RequestInit]
const callsOf = (fetchMock: ReturnType<typeof stubFetch>) =>
  fetchMock.mock.calls as unknown as FetchCall[]

const sentHeaders = (fetchMock: ReturnType<typeof stubFetch>) =>
  new Headers(callsOf(fetchMock)[0][1].headers)

describe('createGraphqlClient', () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('ログイン中は GraphQL リクエストに Authorization: Bearer <ID トークン> を付ける', async () => {
    const fetchMock = stubFetch()
    const client = createGraphqlClient({
      url: 'http://example.test/graphql',
      getIdToken: async () => 'token-123',
    })

    await client.query('query Smoke { __typename }', {}).toPromise()

    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(callsOf(fetchMock)[0][0]).toBe('http://example.test/graphql')
    expect(sentHeaders(fetchMock).get('Authorization')).toBe('Bearer token-123')
  })

  it('ミューテーションにも Authorization ヘッダーを付ける', async () => {
    const fetchMock = stubFetch()
    const client = createGraphqlClient({
      url: 'http://example.test/graphql',
      getIdToken: async () => 'token-123',
    })

    await client.mutation('mutation Smoke { __typename }', {}).toPromise()

    expect(sentHeaders(fetchMock).get('Authorization')).toBe('Bearer token-123')
  })

  it('リクエストごとに最新の ID トークンを取得する（更新は SDK に任せる）', async () => {
    const fetchMock = stubFetch()
    const getIdToken = vi.fn().mockResolvedValueOnce('old').mockResolvedValueOnce('refreshed')
    const client = createGraphqlClient({ url: 'http://example.test/graphql', getIdToken })

    await client.query('query A { __typename }', {}, { requestPolicy: 'network-only' }).toPromise()
    await client.query('query B { __typename }', {}, { requestPolicy: 'network-only' }).toPromise()

    const authorizations = callsOf(fetchMock).map((call) =>
      new Headers(call[1].headers).get('Authorization'),
    )
    expect(authorizations).toEqual(['Bearer old', 'Bearer refreshed'])
  })

  it('未ログイン（トークンなし）なら Authorization ヘッダーを付けない', async () => {
    const fetchMock = stubFetch()
    const client = createGraphqlClient({
      url: 'http://example.test/graphql',
      getIdToken: async () => null,
    })

    await client.query('query Smoke { __typename }', {}).toPromise()

    expect(sentHeaders(fetchMock).has('Authorization')).toBe(false)
  })

  it('ID トークンの取得に失敗しても、リクエストは止まらずヘッダー無しで送られる', async () => {
    const fetchMock = stubFetch()
    const client = createGraphqlClient({
      url: 'http://example.test/graphql',
      getIdToken: async () => {
        throw new Error('auth/network-request-failed')
      },
    })

    const result = await client.query('query Smoke { __typename }', {}).toPromise()

    expect(result.error).toBeUndefined()
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(sentHeaders(fetchMock).get('Authorization')).toBeNull()
  })
})
