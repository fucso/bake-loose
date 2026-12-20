import { afterEach, describe, expect, it, vi } from 'vitest'
import { gql } from 'urql'

vi.mock('./firebase', () => ({ firebaseAuth: { currentUser: null } }))

import { createGraphqlClient } from './graphql-client'

const query = gql`
  query Projects {
    projects {
      id
    }
  }
`

const runQuery = async (getIdToken: () => Promise<string | undefined>) => {
  const fetchStub = vi.fn(async () => new Response(JSON.stringify({ data: { projects: [] } })))
  vi.stubGlobal('fetch', fetchStub)
  await createGraphqlClient(getIdToken).query(query, {}).toPromise()
  const init = fetchStub.mock.calls[0] as unknown as [unknown, RequestInit]
  return new Headers(init[1].headers)
}

describe('createGraphqlClient', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('ログイン中は Authorization ヘッダーに ID トークンを付ける', async () => {
    const headers = await runQuery(async () => 'id-token-1')

    expect(headers.get('Authorization')).toBe('Bearer id-token-1')
  })

  it('未ログイン時は Authorization ヘッダーを付けない', async () => {
    const headers = await runQuery(async () => undefined)

    expect(headers.has('Authorization')).toBe(false)
  })
})
