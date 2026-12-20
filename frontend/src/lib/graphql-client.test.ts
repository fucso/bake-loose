import { describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'
import { createGraphqlClient } from './graphql-client'

const query = gql`
  query Projects {
    projects {
      id
    }
  }
`

const createFetchMock = () =>
  vi.fn<typeof fetch>(async () =>
    new Response(JSON.stringify({ data: { projects: [] } }), {
      headers: { 'Content-Type': 'application/json' },
    }),
  )

const sentHeaders = (fetchMock: ReturnType<typeof createFetchMock>, call: number) =>
  new Headers(fetchMock.mock.calls[call][1]?.headers)

describe('createGraphqlClient', () => {
  it('トークンがあるとき Authorization: Bearer ヘッダー付きでリクエストする', async () => {
    const fetchMock = createFetchMock()
    const client = createGraphqlClient({ getIdToken: async () => 'token-1', fetch: fetchMock })

    await client.query(query, {}).toPromise()

    expect(sentHeaders(fetchMock, 0).get('Authorization')).toBe('Bearer token-1')
  })

  it('トークンがないとき Authorization ヘッダーを付けない', async () => {
    const fetchMock = createFetchMock()
    const client = createGraphqlClient({ getIdToken: async () => null, fetch: fetchMock })

    await client.query(query, {}).toPromise()

    expect(sentHeaders(fetchMock, 0).has('Authorization')).toBe(false)
  })

  it('リクエストごとにトークンを取得し直す', async () => {
    const fetchMock = createFetchMock()
    const tokens = ['token-1', 'token-2']
    const client = createGraphqlClient({
      getIdToken: async () => tokens.shift() ?? null,
      fetch: fetchMock,
    })

    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()
    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()

    expect(sentHeaders(fetchMock, 0).get('Authorization')).toBe('Bearer token-1')
    expect(sentHeaders(fetchMock, 1).get('Authorization')).toBe('Bearer token-2')
  })

  it('既存のリクエストヘッダーを保持する', async () => {
    const fetchMock = createFetchMock()
    const client = createGraphqlClient({ getIdToken: async () => 'token-1', fetch: fetchMock })

    await client.query(query, {}).toPromise()

    expect(sentHeaders(fetchMock, 0).get('Content-Type')).toBe('application/json')
  })
})
