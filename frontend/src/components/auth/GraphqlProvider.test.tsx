import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { useQuery } from 'urql'

import { useAuth } from '@/lib/auth-context'
import { createFakeAuthService } from '../../../test/mocks/auth'
import { AuthProvider } from './AuthProvider'
import { GraphqlProvider } from './GraphqlProvider'

const Probe = () => {
  const { signInWithGoogle } = useAuth()
  const [result, reexecute] = useQuery({ query: 'query Smoke { __typename }' })
  return (
    <div>
      <p data-testid="data">{result.data ? 'loaded' : 'pending'}</p>
      <button onClick={signInWithGoogle}>login</button>
      <button onClick={() => reexecute({ requestPolicy: 'network-only' })}>refetch</button>
    </div>
  )
}

const stubFetch = () => {
  const fetchMock = vi.fn(async () =>
    new Response(JSON.stringify({ data: { __typename: 'Query' } }), {
      headers: { 'content-type': 'application/json' },
    }),
  )
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

const authorizationOf = (call: unknown) =>
  new Headers((call as [string, RequestInit])[1].headers).get('Authorization')

const renderProbe = (user: { uid: string } | null) =>
  render(
    <AuthProvider service={createFakeAuthService({ user, token: 'id-token-abc' })}>
      <GraphqlProvider>
        <Probe />
      </GraphqlProvider>
    </AuthProvider>,
  )

describe('GraphqlProvider', () => {
  it('ログイン後の GraphQL リクエストに Authorization ヘッダーが付く', async () => {
    const fetchMock = stubFetch()
    renderProbe({ uid: 'u1' })

    await waitFor(() => expect(screen.getByTestId('data')).toHaveTextContent('loaded'))

    expect(fetchMock).toHaveBeenCalled()
    expect(authorizationOf(fetchMock.mock.calls[0])).toBe('Bearer id-token-abc')
  })

  it('画面上でログインした後のリクエストにも Authorization ヘッダーが付く', async () => {
    const fetchMock = stubFetch()
    renderProbe(null)
    await waitFor(() => expect(fetchMock).toHaveBeenCalled())
    expect(authorizationOf(fetchMock.mock.calls[0])).toBeNull()

    await act(async () => {
      fireEvent.click(screen.getByText('login'))
    })
    await waitFor(() => {
      const last = fetchMock.mock.calls[fetchMock.mock.calls.length - 1]
      expect(authorizationOf(last)).toBe('Bearer id-token-abc')
    })
  })
})
