import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'

import { createFakeAuthClient } from '../../../test/mocks/auth'
import { AuthContext } from '@/lib/auth'
import LoginPage from '@/pages/LoginPage'
import RequireAuth from './RequireAuth'
import { AccountMenu } from './AccountMenu'

const renderWithAccountMenu = () => {
  const auth = createFakeAuthClient({ status: 'signedIn', uid: 'user-1' })
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      {
        element: <RequireAuth />,
        children: [
          { path: '/projects', element: <p>プロジェクト一覧</p> },
          {
            path: '/projects/1',
            element: (
              <>
                <AccountMenu />
                <p>プロジェクト詳細</p>
              </>
            ),
          },
        ],
      },
    ],
    { initialEntries: ['/projects', '/projects/1'] },
  )
  render(
    <AuthContext value={auth}>
      <RouterProvider router={router} />
    </AuthContext>,
  )
  return { auth, router }
}

describe('AccountMenu', () => {
  it('メニューは折りたたまれていて、開くとログアウトだけが並ぶ', async () => {
    renderWithAccountMenu()

    expect(screen.queryByRole('menuitem')).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'アカウントメニュー' }))

    const items = await screen.findAllByRole('menuitem')
    expect(items.map((item) => item.textContent)).toEqual(['ログアウト'])
  })

  it('ログアウトすると /login に移り、履歴を戻ってもログイン前の画面は表示されない', async () => {
    const { auth, router } = renderWithAccountMenu()

    fireEvent.click(screen.getByRole('button', { name: 'アカウントメニュー' }))
    fireEvent.click(await screen.findByRole('menuitem', { name: 'ログアウト' }))

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(auth.getState()).toEqual({ status: 'signedOut' })

    await act(() => router.navigate(-1))

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(screen.queryByText('プロジェクト一覧')).not.toBeInTheDocument()
  })
})
