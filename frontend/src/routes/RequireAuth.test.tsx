import { render, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createMemoryRouter, RouterProvider, useLocation } from 'react-router-dom'
import { gql, useQuery } from 'urql'
import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient, createFakeUser } from '../../test/mocks/auth'
import LoginPage from '@/pages/LoginPage'
import ProjectsPage from '@/pages/ProjectsPage'
import RequireAuth from './RequireAuth'

const ProtectedScreen = () => {
  const location = useLocation()
  const [{ fetching }] = useQuery({ query: gql`query Projects { projects { id } }` })
  return (
    <p>
      保護された画面 {location.pathname}
      {location.search} {fetching ? 'loading' : 'loaded'}
    </p>
  )
}

const renderAt = (url: string, client: ReturnType<typeof createFakeAuthClient>) => {
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      { element: <RequireAuth />, children: [{ path: '*', element: <ProtectedScreen /> }] },
    ],
    { initialEntries: [url] },
  )
  render(
    <AuthProvider client={client}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )
  return router
}

describe('RequireAuth', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('未ログインで開くと /login に移り、Google ログイン後に開こうとしていた URL へ戻る', async () => {
    const router = renderAt('/projects/1?tab=trials', createFakeAuthClient())

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(screen.queryByText(/保護された画面/)).not.toBeInTheDocument()

    screen.getByRole('button', { name: 'Google でログイン' }).click()

    await waitFor(() => expect(screen.getByText(/保護された画面/)).toBeInTheDocument())
    expect(router.state.location.pathname).toBe('/projects/1')
    expect(router.state.location.search).toBe('?tab=trials')
  })

  it('ログイン済みなら子ルートを表示し、GraphQL リクエストに ID トークンを付ける', async () => {
    const fetchMock = vi.fn(async () => Response.json({ data: { projects: [] } }))
    vi.stubGlobal('fetch', fetchMock)

    renderAt('/projects', createFakeAuthClient({ initialUser: createFakeUser('token-abc') }))

    await waitFor(() => expect(screen.getByText(/loaded/)).toBeInTheDocument())
    const init = (fetchMock.mock.calls[0] as unknown as [string, RequestInit])[1]
    expect(new Headers(init.headers).get('Authorization')).toBe('Bearer token-abc')
  })

  it('ログイン状態の確定を待つ間は子ルートも /login も表示しない', () => {
    const client = { ...createFakeAuthClient(), onUserChange: () => () => {} }
    const router = renderAt('/projects', client)

    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/projects')
  })

  it('ID トークンの取得に失敗したら、読み込み中のまま固まらずエラー表示になる', async () => {
    const fetchMock = vi.fn(async () => Response.json({ data: { projects: [] } }))
    vi.stubGlobal('fetch', fetchMock)
    const user = {
      uid: 'user-1',
      getIdToken: async () => {
        throw new Error('auth/network-request-failed')
      },
    }
    const router = createMemoryRouter(
      [{ element: <RequireAuth />, children: [{ path: '/projects', element: <ProjectsPage /> }] }],
      { initialEntries: ['/projects'] },
    )
    render(
      <AuthProvider client={createFakeAuthClient({ initialUser: user })}>
        <RouterProvider router={router} />
      </AuthProvider>,
    )

    expect(await screen.findByText('プロジェクトの取得に失敗しました')).toBeInTheDocument()
    expect(screen.queryByText('読み込み中...')).not.toBeInTheDocument()
    expect(fetchMock).not.toHaveBeenCalled()
  })
})
