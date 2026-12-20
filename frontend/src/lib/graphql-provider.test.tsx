import { act, render } from '@testing-library/react'
import { useClient, type Client } from 'urql'
import { describe, expect, it } from 'vitest'
import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthProvider } from './auth'
import { GraphqlProvider } from './graphql-provider'

describe('GraphqlProvider', () => {
  it('ログアウトで GraphQL クライアントを作り直し、前のユーザーのキャッシュを破棄する', () => {
    const fake = createFakeAuthClient({ status: 'signedIn' })
    const clients: Client[] = []
    const Probe = () => {
      clients.push(useClient())
      return null
    }
    render(
      <AuthProvider client={fake.client}>
        <GraphqlProvider>
          <Probe />
        </GraphqlProvider>
      </AuthProvider>,
    )
    const before = clients[clients.length - 1]

    act(() => fake.set({ status: 'signedOut' }))

    expect(clients[clients.length - 1]).not.toBe(before)
  })
})
