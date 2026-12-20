import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { gql, useQuery } from 'urql'
import { describe, expect, it, vi } from 'vitest'
import { FakeAuthProvider } from '../../test/mocks/auth'
import { useAuth } from './auth-context'
import { GraphqlProvider } from './graphql-provider'

const ProjectsQuery = gql`
  query Projects {
    projects {
      id
      name
    }
  }
`

const Projects = () => {
  const [{ data }] = useQuery({ query: ProjectsQuery })
  return <p data-testid="names">{data?.projects.map((p: { name: string }) => p.name).join(',')}</p>
}

const Controls = () => {
  const { signIn, signOut } = useAuth()
  return (
    <>
      <button onClick={() => void signOut()}>logout</button>
      <button onClick={() => void signIn()}>login</button>
    </>
  )
}

describe('GraphqlProvider', () => {
  it('ログアウトして別ユーザーでログインしても前のユーザーのキャッシュを使わない', async () => {
    let user = 'A'
    const fetchMock = vi.fn<typeof fetch>(
      async () =>
        new Response(JSON.stringify({ data: { projects: [{ id: '1', name: `data-of-${user}`, __typename: 'Project' }] } }), {
          headers: { 'Content-Type': 'application/json' },
        }),
    )
    render(
      <FakeAuthProvider initialStatus="signedIn">
        <GraphqlProvider getIdToken={async () => `token-${user}`} fetch={fetchMock}>
          <Controls />
          <Projects />
        </GraphqlProvider>
      </FakeAuthProvider>,
    )
    await waitFor(() => expect(screen.getByTestId('names')).toHaveTextContent('data-of-A'))

    fireEvent.click(screen.getByText('logout'))
    user = 'B'
    fireEvent.click(screen.getByText('login'))

    await waitFor(() => expect(screen.getByTestId('names')).toHaveTextContent('data-of-B'))
    expect(new Headers(fetchMock.mock.calls[fetchMock.mock.calls.length - 1][1]?.headers).get('Authorization')).toBe('Bearer token-B')
  })
})
