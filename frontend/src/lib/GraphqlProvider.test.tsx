import { act, render, screen, waitFor } from '@testing-library/react'
import { gql, useQuery } from 'urql'
import { describe, expect, it, vi } from 'vitest'
import { AuthProvider, useAuth, type AuthPort } from './auth'
import { GraphqlProvider } from './GraphqlProvider'

const query = gql`
  query Me {
    me
  }
`

const Me = () => {
  const [{ data }] = useQuery({ query })
  const { signInWithGoogle, signOut } = useAuth()
  return (
    <>
      <p>me: {data?.me ?? '-'}</p>
      <button onClick={signInWithGoogle}>in</button>
      <button onClick={signOut}>out</button>
    </>
  )
}

describe('GraphqlProvider', () => {
  it('ログアウト後に別のユーザーでログインしても、前のユーザーのキャッシュを返さない', async () => {
    let user = 'A'
    let listener: (signedIn: boolean) => void = () => {}
    const auth: AuthPort = {
      subscribe: (cb) => {
        listener = cb
        cb(true)
        return () => {}
      },
      signInWithGoogle: async () => {},
      signOut: async () => {},
      getIdToken: async () => `token-${user}`,
    }
    const fetchMock = vi.fn(async (_url: unknown, init?: RequestInit) => {
      const who = new Headers(init?.headers).get('Authorization')?.replace('Bearer token-', '')
      return new Response(JSON.stringify({ data: { me: who } }), {
        headers: { 'Content-Type': 'application/json' },
      })
    })

    render(
      <AuthProvider auth={auth}>
        <GraphqlProvider auth={auth} fetchImpl={fetchMock as unknown as typeof fetch}>
          <Me />
        </GraphqlProvider>
      </AuthProvider>,
    )
    await waitFor(() => expect(screen.getByText('me: A')).toBeInTheDocument())

    act(() => listener(false))
    user = 'B'
    act(() => listener(true))

    await waitFor(() => expect(screen.getByText('me: B')).toBeInTheDocument())
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })
})
