import { afterEach, describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'

import { createGraphqlClient } from './graphql-client'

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
