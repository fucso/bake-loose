import { describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'
import { createGraphqlClient } from './graphql-client'

const query = gql`
  query Ping {
    ping
  }
`

const run = async (getIdToken: () => Promise<string | undefined>) => {
  const fetchMock = vi.fn<typeof fetch>(async () => new Response(JSON.stringify({ data: { ping: 'ok' } })))
  const client = createGraphqlClient({
    url: 'http://localhost/graphql',
    getIdToken,
    fetch: fetchMock,
  })
  await client.query(query, {}).toPromise()
  const init = fetchMock.mock.calls[0][1]
  return new Headers(init?.headers)
}

describe('graphqlClient', () => {
  it('ログイン中は Authorization ヘッダーに ID トークンを付ける', async () => {
    const headers = await run(async () => 'token-123')
    expect(headers.get('Authorization')).toBe('Bearer token-123')
    expect(headers.get('Content-Type')).toBe('application/json')
  })

  it('未ログインのときは Authorization ヘッダーを付けない', async () => {
    const headers = await run(async () => undefined)
    expect(headers.has('Authorization')).toBe(false)
  })
})
