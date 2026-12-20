import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'

import { createFakeAuthService } from '../../../test/mocks/auth'
import { AccountMenu } from './AccountMenu'
import { AuthProvider } from './AuthProvider'

const renderMenu = () => {
  const service = createFakeAuthService({ user: { uid: 'u1' } })
  const signOut = vi.spyOn(service, 'signOut')
  const router = createMemoryRouter(
    [
      { path: '/projects', element: <AccountMenu /> },
      { path: '/login', element: <p>login page</p> },
    ],
    { initialEntries: ['/projects'] },
  )
  render(
    <AuthProvider service={service}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )
  return { router, signOut }
}

const openMenu = () => {
  fireEvent.click(screen.getByRole('button', { name: 'アカウント' }))
}

describe('AccountMenu', () => {
  it('初期状態では折りたたまれていて、開くとログアウトだけが入っている', async () => {
    renderMenu()
    expect(screen.queryByRole('menuitem')).not.toBeInTheDocument()

    openMenu()

    const items = await screen.findAllByRole('menuitem')
    expect(items.map((item) => item.textContent)).toEqual(['ログアウト'])
  })

  it('ログアウトするとサインアウトして /login へ移り、戻り先は残らない', async () => {
    const { router, signOut } = renderMenu()
    openMenu()

    await act(async () => {
      fireEvent.click(await screen.findByRole('menuitem', { name: 'ログアウト' }))
    })

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(signOut).toHaveBeenCalledTimes(1)
    expect(router.state.location.state).toBeNull()
    expect(screen.getByText('login page')).toBeInTheDocument()
  })
})
