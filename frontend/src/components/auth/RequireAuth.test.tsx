import { render, screen } from '@testing-library/react'
import { createMemoryRouter, RouterProvider, useLocation } from 'react-router-dom'
import { describe, expect, it } from 'vitest'

import { createFakeAuthService } from '../../../test/mocks/auth'
import { AuthProvider } from './AuthProvider'
import { RequireAuth } from './RequireAuth'

const LoginProbe = () => {
  const location = useLocation()
  const from = (location.state as { from?: { pathname: string } } | null)?.from
  return <p>login page from={from?.pathname}</p>
}

const renderAt = (path: string, service = createFakeAuthService()) => {
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginProbe /> },
      { element: <RequireAuth />, children: [{ path: '/secret', element: <p>secret</p> }] },
    ],
    { initialEntries: [path] },
  )
  render(
    <AuthProvider service={service}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )
  return router
}

describe('RequireAuth', () => {
  it('未ログインなら元の URL を持たせて /login へ移す', async () => {
    const router = renderAt('/secret')

    expect(await screen.findByText('login page from=/secret')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
    expect(screen.queryByText('secret')).not.toBeInTheDocument()
  })

  it('ログイン中は子ルートを表示する', async () => {
    renderAt('/secret', createFakeAuthService({ user: { uid: 'u1' } }))

    expect(await screen.findByText('secret')).toBeInTheDocument()
  })

  it('ログイン状態が確定するまでは読み込み中を表示し、画面も /login も出さない', () => {
    renderAt('/secret', { ...createFakeAuthService(), subscribe: () => () => {} })

    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(screen.queryByText('secret')).not.toBeInTheDocument()
    expect(screen.queryByText(/login page/)).not.toBeInTheDocument()
  })
})
