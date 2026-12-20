import { gql } from 'urql'
import { describe, expect, it } from 'vitest'
import { createGraphqlClient } from './graphql-client'

const query = gql`
  query Ping {
    ping
  }
`

const run = async (getIdToken: () => Promise<string | null>) => {
  const requests: Headers[] = []
  const fakeFetch: typeof fetch = async (_input, init) => {
    requests.push(new Headers(init?.headers))
    return new Response(JSON.stringify({ data: { ping: 'pong' } }), {
      headers: { 'Content-Type': 'application/json' },
    })
  }
  const client = createGraphqlClient({ getIdToken, fetch: fakeFetch })
  await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()
  return requests
}

describe('createGraphqlClient', () => {
  it('トークンがあるとき Authorization ヘッダに Bearer トークンを付ける', async () => {
    const [headers] = await run(async () => 'id-token-1')

    expect(headers.get('Authorization')).toBe('Bearer id-token-1')
    expect(headers.get('Content-Type')).toBe('application/json')
  })

  it('トークンがないとき Authorization ヘッダを付けない', async () => {
    const [headers] = await run(async () => null)

    expect(headers.has('Authorization')).toBe(false)
  })

  it('リクエストごとにトークンを取得し直す', async () => {
    let n = 0
    const requests: Headers[] = []
    const fakeFetch: typeof fetch = async (_input, init) => {
      requests.push(new Headers(init?.headers))
      return new Response(JSON.stringify({ data: { ping: 'pong' } }), {
        headers: { 'Content-Type': 'application/json' },
      })
    }
    const client = createGraphqlClient({ getIdToken: async () => `token-${++n}`, fetch: fakeFetch })

    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()
    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()

    expect(requests.map((h) => h.get('Authorization'))).toEqual(['Bearer token-1', 'Bearer token-2'])
  })
})
