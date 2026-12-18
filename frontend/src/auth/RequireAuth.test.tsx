import { render, screen } from '@testing-library/react'
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom'
import { describe, expect, it } from 'vitest'

import { AuthContext, type AuthState } from './auth-context'
import { RequireAuth } from './RequireAuth'

const auth = (overrides: Partial<AuthState>): AuthState => ({
  loading: false,
  uid: null,
  signedOutByUser: false,
  signIn: async () => {},
  signOut: async () => {},
  ...overrides,
})

const LoginProbe = () => {
  const location = useLocation()
  const from = (location.state as { from?: { pathname: string } } | null)?.from?.pathname
  return <p>login (from {from ?? 'none'})</p>
}

const renderAt = (state: AuthState, path: string) =>
  render(
    <AuthContext.Provider value={state}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/login" element={<LoginProbe />} />
          <Route element={<RequireAuth />}>
            <Route path="/projects/:id" element={<p>protected</p>} />
          </Route>
        </Routes>
      </MemoryRouter>
    </AuthContext.Provider>,
  )

describe('RequireAuth', () => {
  it('未ログインなら開こうとした URL を引き継いで /login に移る', () => {
    renderAt(auth({}), '/projects/1')
    expect(screen.getByText('login (from /projects/1)')).toBeInTheDocument()
  })

  it('ログアウト直後は開いていた URL を引き継がずに /login に移る', () => {
    renderAt(auth({ signedOutByUser: true }), '/projects/1')
    expect(screen.getByText('login (from none)')).toBeInTheDocument()
  })

  it('ログイン中なら子ルートを表示する', () => {
    renderAt(auth({ uid: 'u1' }), '/projects/1')
    expect(screen.getByText('protected')).toBeInTheDocument()
  })

  it('判定中は /login に移らずローディングを表示する', () => {
    renderAt(auth({ loading: true }), '/projects/1')
    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(screen.queryByText(/login/)).not.toBeInTheDocument()
  })
})
