import { afterEach, describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'
import { createGraphqlClient } from './graphql-client'

const query = gql`
  query Projects {
    projects {
      id
    }
  }
`

const stubFetch = () => {
  const fetchMock = vi.fn(async () =>
    Response.json({ data: { projects: [] } }, { headers: { 'Content-Type': 'application/json' } }),
  )
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

const sentHeaders = (fetchMock: ReturnType<typeof stubFetch>, call: number) =>
  new Headers((fetchMock.mock.calls[call] as unknown as [string, RequestInit])[1].headers)

describe('createGraphqlClient', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('query と mutation のどちらにも Authorization: Bearer <ID トークン> を付ける', async () => {
    const fetchMock = stubFetch()
    const client = createGraphqlClient(async () => 'id-token-1')

    await client.query(query, {}).toPromise()
    await client.mutation(gql`mutation Touch { touch }`, {}).toPromise()

    expect(fetchMock).toHaveBeenCalledTimes(2)
    expect(sentHeaders(fetchMock, 0).get('Authorization')).toBe('Bearer id-token-1')
    expect(sentHeaders(fetchMock, 1).get('Authorization')).toBe('Bearer id-token-1')
    expect(sentHeaders(fetchMock, 0).get('Content-Type')).toBe('application/json')
  })

  it('リクエストのたびにトークンを取り直し、更新後のトークンを送る', async () => {
    const fetchMock = stubFetch()
    const tokens = ['old-token', 'refreshed-token']
    const client = createGraphqlClient(async () => tokens.shift()!)

    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()
    await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()

    expect(sentHeaders(fetchMock, 0).get('Authorization')).toBe('Bearer old-token')
    expect(sentHeaders(fetchMock, 1).get('Authorization')).toBe('Bearer refreshed-token')
  })

  it('ID トークンの取得に失敗したら、リクエストを送らずエラー結果で解決し、unhandled rejection も出さない', async () => {
    const fetchMock = stubFetch()
    const unhandled = vi.fn()
    process.on('unhandledRejection', unhandled)
    const failure = Object.assign(new Error('Firebase: Error (auth/network-request-failed).'), {
      code: 'auth/network-request-failed',
    })
    const client = createGraphqlClient(async () => {
      throw failure
    })

    try {
      const result = await client.query(query, {}).toPromise()
      // 未処理の rejection は次のタスクで検知されるので、1 周待ってから確認する
      await new Promise((resolve) => setTimeout(resolve, 0))

      expect(result.data).toBeUndefined()
      expect(result.error?.networkError).toBe(failure)
      expect(fetchMock).not.toHaveBeenCalled()
      expect(unhandled).not.toHaveBeenCalled()
    } finally {
      process.off('unhandledRejection', unhandled)
    }
  })

  it('トークン取得に失敗したあとも、次のリクエストは取り直したトークンで送れる', async () => {
    const fetchMock = stubFetch()
    const getIdToken = vi
      .fn<() => Promise<string>>()
      .mockRejectedValueOnce(new Error('auth/network-request-failed'))
      .mockResolvedValue('recovered-token')
    const client = createGraphqlClient(getIdToken)

    const failed = await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()
    const recovered = await client.query(query, {}, { requestPolicy: 'network-only' }).toPromise()

    expect(failed.error).toBeDefined()
    expect(recovered.error).toBeUndefined()
    expect(sentHeaders(fetchMock, 0).get('Authorization')).toBe('Bearer recovered-token')
  })
})
