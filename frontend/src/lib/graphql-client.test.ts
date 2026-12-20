import { afterEach, describe, expect, it, vi } from 'vitest'

import { createGraphqlClient } from './graphql-client'

const QUERY = 'query Projects { projects { id } }'

describe('createGraphqlClient', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('ID トークンの取得に失敗したら、読み込み中のままにせず結果を返す', async () => {
    const fetchMock = vi.fn<typeof fetch>(async () => new Response('unauthorized', { status: 401 }))
    vi.stubGlobal('fetch', fetchMock)
    const client = createGraphqlClient(async () => {
      throw new Error('auth/network-request-failed')
    })

    const result = await Promise.race([
      client.query(QUERY, {}).toPromise(),
      new Promise<'pending'>((resolve) => setTimeout(() => resolve('pending'), 1000)),
    ])

    expect(result).not.toBe('pending')
    expect(result).toMatchObject({ error: expect.anything() })
  })
})
