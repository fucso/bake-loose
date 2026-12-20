import { render, screen, waitFor, fireEvent } from '@testing-library/react'
import { useState } from 'react'
import { gql, useQuery } from 'urql'
import { describe, expect, it, vi } from 'vitest'
import { StaticAuthProvider, type AuthState } from '@/lib/auth'
import { createGraphqlClient } from '@/lib/graphql-client'
import GraphqlProvider from './GraphqlProvider'

const Me = gql`
  query Me {
    me
  }
`

const View = () => {
  const [{ data }] = useQuery({ query: Me })
  return <p>{data?.me ?? '...'}</p>
}

describe('GraphqlProvider', () => {
  it('ログイン状態が変わるとクライアントを作り直し、別ユーザーに前のキャッシュを見せない', async () => {
    let token = 'A'
    const fetchMock = vi.fn<typeof fetch>(async (_i, init) => {
      const auth = new Headers(init?.headers).get('Authorization')
      return new Response(JSON.stringify({ data: { me: `data-for-${auth}` } }))
    })
    const createClient = () =>
      createGraphqlClient({
        url: 'http://localhost/graphql',
        getIdToken: async () => token,
        fetch: fetchMock,
      })

    const Harness = () => {
      const [state, setState] = useState<AuthState>('signedIn')
      return (
        <StaticAuthProvider
          value={{
            state,
            signIn: async () => {},
            signOut: async () => {},
          }}
        >
          <button
            onClick={() => {
              token = 'B'
              setState((s) => (s === 'signedIn' ? 'signedOut' : 'signedIn'))
            }}
          >
            toggle
          </button>
          <GraphqlProvider createClient={createClient}>
            <View />
          </GraphqlProvider>
        </StaticAuthProvider>
      )
    }

    render(<Harness />)
    await waitFor(() => expect(screen.getByText('data-for-Bearer A')).toBeInTheDocument())

    fireEvent.click(screen.getByText('toggle'))
    fireEvent.click(screen.getByText('toggle'))
    await waitFor(() => expect(screen.getByText('data-for-Bearer B')).toBeInTheDocument())
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })
})
