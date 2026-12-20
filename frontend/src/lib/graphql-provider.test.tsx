import { act, render } from '@testing-library/react'
import { useClient, type Client } from 'urql'
import { describe, expect, it, vi } from 'vitest'
import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthProvider } from './auth'
import { GraphqlProvider } from './graphql-provider'

vi.mock('./firebase', () => ({ firebaseAuth: { currentUser: null } }))

describe('GraphqlProvider', () => {
  it('ログインしているユーザーが変わると別のクライアントに切り替わる', async () => {
    const auth = createFakeAuthClient({ uid: 'user-a' })
    const seen: Client[] = []
    const Probe = () => {
      seen.push(useClient())
      return null
    }

    render(
      <AuthProvider client={auth}>
        <GraphqlProvider>
          <Probe />
        </GraphqlProvider>
      </AuthProvider>,
    )
    const clientOfA = seen[seen.length - 1]

    await act(() => auth.signOut())
    await act(() => auth.signInWithGoogle())

    expect(seen[seen.length - 1]).not.toBe(clientOfA)
  })

  it('同じユーザーのまま再描画してもクライアントは変わらない', () => {
    const auth = createFakeAuthClient({ uid: 'user-a' })
    const seen: Client[] = []
    const Probe = () => {
      seen.push(useClient())
      return null
    }
    const tree = (
      <AuthProvider client={auth}>
        <GraphqlProvider>
          <Probe />
        </GraphqlProvider>
      </AuthProvider>
    )

    const { rerender } = render(tree)
    const settled = seen[seen.length - 1]
    rerender(tree)

    expect(seen[seen.length - 1]).toBe(settled)
  })
})
