import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { useQuery } from 'urql'

import { createFakeAuthClient } from '../../../test/mocks/auth'
import { AuthContext, type AuthState } from '@/lib/auth'
import LoginPage from '@/pages/LoginPage'
import RequireAuth from './RequireAuth'

const ProjectsProbe = () => {
  const [{ data }] = useQuery<{ projects: { id: string; name: string }[] }>({
    query: 'query Projects { projects { id name } }',
  })
  return <p>{data ? `取得: ${data.projects[0].name}` : '保護された画面'}</p>
}

/** GraphQL へのリクエストを記録し、固定のプロジェクト一覧を返す fetch */
const stubFetch = () => {
  const fetchMock = vi.fn<typeof fetch>(async () =>
    Response.json({ data: { projects: [{ id: '1', name: 'ピザ生地研究' }] } }),
  )
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

const renderApp = (initialState: AuthState, initialPath: string) => {
  const auth = createFakeAuthClient(initialState, { idToken: 'id-token-123' })
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      { element: <RequireAuth />, children: [{ path: '/projects/:id', element: <ProjectsProbe /> }] },
    ],
    { initialEntries: [initialPath] },
  )
  render(
    <AuthContext value={auth}>
      <RouterProvider router={router} />
    </AuthContext>,
  )
  return { auth, router }
}

describe('RequireAuth', () => {
  let fetchMock: ReturnType<typeof stubFetch>
  beforeEach(() => {
    fetchMock = stubFetch()
  })
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('ログイン状態の復元中はローディングを表示し、GraphQL リクエストを送らない', () => {
    renderApp({ status: 'loading' }, '/projects/1')

    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it('未ログインで開くと /login に移り、ログイン後は開こうとしていた URL の画面を表示する', async () => {
    const { router } = renderApp({ status: 'signedOut' }, '/projects/1?tab=trials#top')

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
    expect(fetchMock).not.toHaveBeenCalled()

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByText('取得: ピザ生地研究')).toBeInTheDocument()
    const { pathname, search, hash } = router.state.location
    expect(`${pathname}${search}${hash}`).toBe('/projects/1?tab=trials#top')
  })

  it('ログイン後の GraphQL リクエストに Authorization ヘッダーで ID トークンを付ける', async () => {
    renderApp({ status: 'signedOut' }, '/projects/1')

    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => expect(fetchMock).toHaveBeenCalled())
    const headers = new Headers(fetchMock.mock.calls[0][1]?.headers)
    expect(headers.get('Authorization')).toBe('Bearer id-token-123')
  })

  it('ログアウトするとログイン画面に移り、GraphQL のキャッシュを次のログインに持ち越さない', async () => {
    const { auth } = renderApp({ status: 'signedIn', uid: 'user-1' }, '/projects/1')
    expect(await screen.findByText('取得: ピザ生地研究')).toBeInTheDocument()

    await auth.signOut()
    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()

    auth.setState({ status: 'signedIn', uid: 'user-2' })
    expect(await screen.findByText('取得: ピザ生地研究')).toBeInTheDocument()
    // 別ユーザーとしてもう一度取得し直している（前のユーザーのキャッシュを表示していない）
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })
})
