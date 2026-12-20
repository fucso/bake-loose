import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { createFakeAuthClient } from '../../../test/mocks/auth'
import { AuthProvider } from '@/lib/auth'
import LoginPage from '@/pages/LoginPage'
import RequireAuth from '@/routes/RequireAuth'
import AccountMenu from './AccountMenu'

const renderApp = () => {
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      {
        element: <RequireAuth />,
        children: [
          {
            path: '/projects',
            element: (
              <>
                <p>プロジェクト一覧</p>
                <AccountMenu />
              </>
            ),
          },
        ],
      },
    ],
    { initialEntries: ['/projects'] },
  )
  render(
    <AuthProvider client={createFakeAuthClient({ uid: 'u1' })}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )
  return router
}

describe('AccountMenu', () => {
  it('開くまでログアウトボタンは見えない', async () => {
    renderApp()

    await screen.findByText('プロジェクト一覧')
    expect(screen.queryByRole('button', { name: 'ログアウト' })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'アカウントメニュー' }))

    expect(screen.getByRole('button', { name: 'ログアウト' })).toBeInTheDocument()
  })

  it('ログアウトすると /login に遷移し、戻る操作でも保護された画面は表示されない', async () => {
    const router = renderApp()
    await screen.findByText('プロジェクト一覧')

    fireEvent.click(screen.getByRole('button', { name: 'アカウントメニュー' }))
    fireEvent.click(screen.getByRole('button', { name: 'ログアウト' }))

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login')
    })
    await router.navigate(-1)

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(screen.queryByText('プロジェクト一覧')).not.toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
  })
})
