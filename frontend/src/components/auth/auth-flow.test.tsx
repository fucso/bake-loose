import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { useState, type ReactNode } from 'react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'
import { StaticAuthProvider, type AuthState } from '@/lib/auth'
import LoginPage from '@/pages/LoginPage'
import RootLayout from '@/layouts/RootLayout'
import RequireAuth from './RequireAuth'

const FakeAuth = ({ initial, children }: { initial: AuthState; children: ReactNode }) => {
  const [state, setState] = useState<AuthState>(initial)
  return (
    <StaticAuthProvider
      value={{
        state,
        signIn: async () => setState('signedIn'),
        signOut: async () => setState('signedOut'),
      }}
    >
      {children}
    </StaticAuthProvider>
  )
}

const renderApp = (initial: AuthState, path: string) => {
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      {
        element: <RequireAuth />,
        children: [
          {
            path: '/',
            element: <RootLayout />,
            children: [{ path: 'projects/:id', element: <p>プロジェクト詳細</p> }],
          },
        ],
      },
    ],
    { initialEntries: [path] },
  )
  render(
    <FakeAuth initial={initial}>
      <RouterProvider router={router} />
    </FakeAuth>,
  )
  return router
}

describe('認証フロー', () => {
  it('未ログインで任意の URL を開くと /login に移り、ログイン後に元の URL へ戻る', async () => {
    const router = renderApp('signedOut', '/projects/7?tab=a')

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => expect(screen.getByText('プロジェクト詳細')).toBeInTheDocument())
    expect(router.state.location.pathname).toBe('/projects/7')
    expect(router.state.location.search).toBe('?tab=a')
  })

  it('折りたたみメニューのログアウトで /login に移り、戻っても元の画面は表示されない', async () => {
    const router = renderApp('signedIn', '/projects/7')
    expect(screen.getByText('プロジェクト詳細')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'ログアウト' })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'アカウント' }))
    fireEvent.click(screen.getByRole('button', { name: 'ログアウト' }))

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    await router.navigate('/projects/7')
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(screen.queryByText('プロジェクト詳細')).not.toBeInTheDocument()
  })

  it('ログインに失敗するとエラーを表示する', async () => {
    const signIn = vi.fn().mockRejectedValue(new Error('popup closed'))
    const router = createMemoryRouter([{ path: '/login', element: <LoginPage /> }], {
      initialEntries: ['/login'],
    })
    render(
      <StaticAuthProvider value={{ state: 'signedOut', signIn, signOut: vi.fn() }}>
        <RouterProvider router={router} />
      </StaticAuthProvider>,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('ログインに失敗しました')
  })
})
