import { describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'
import { createGraphqlClient } from './graphql-client'

const query = gql`
  query Ping {
    ping
  }
`

const requestHeaders = async (getIdToken: () => Promise<string | null>) => {
  const fetchMock = vi.fn(async () =>
    new Response(JSON.stringify({ data: { ping: 'pong' } }), {
      headers: { 'Content-Type': 'application/json' },
    }),
  )
  const client = createGraphqlClient(getIdToken, fetchMock as unknown as typeof fetch)
  await client.query(query, {}).toPromise()
  expect(fetchMock).toHaveBeenCalledTimes(1)
  const [, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit]
  return new Headers(init.headers)
}

describe('createGraphqlClient', () => {
  it('ログイン中は GraphQL リクエストに Authorization: Bearer <ID トークン> を付ける', async () => {
    const headers = await requestHeaders(async () => 'token-123')

    expect(headers.get('Authorization')).toBe('Bearer token-123')
  })

  it('リクエストのたびに最新の ID トークンを取得する', async () => {
    let token = 'old-token'
    const getIdToken = async () => token
    expect((await requestHeaders(getIdToken)).get('Authorization')).toBe('Bearer old-token')

    token = 'refreshed-token'
    expect((await requestHeaders(getIdToken)).get('Authorization')).toBe(
      'Bearer refreshed-token',
    )
  })

  it('未ログインのときは Authorization ヘッダーを付けない', async () => {
    const headers = await requestHeaders(async () => null)

    expect(headers.has('Authorization')).toBe(false)
  })
})

describe('トークン取得に失敗したとき', () => {
  it('クエリを保留のままにせず、トークンなしで送る', async () => {
    const headers = await requestHeaders(async () => {
      throw new Error('auth/network-request-failed')
    })

    expect(headers.has('Authorization')).toBe(false)
  })
})
