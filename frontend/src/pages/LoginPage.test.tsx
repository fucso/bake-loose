import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'

import { AuthContext, type AuthState } from '@/auth/auth-context'
import LoginPage from './LoginPage'

const auth = (overrides: Partial<AuthState>): AuthState => ({
  loading: false,
  uid: null,
  signedOutByUser: false,
  signIn: async () => {},
  signOut: async () => {},
  ...overrides,
})

const renderLogin = (state: AuthState, entry: Parameters<typeof MemoryRouter>[0]['initialEntries']) =>
  render(
    <AuthContext.Provider value={state}>
      <MemoryRouter initialEntries={entry}>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route path="/projects/:id" element={<p>project page</p>} />
          <Route path="/projects" element={<p>projects page</p>} />
        </Routes>
      </MemoryRouter>
    </AuthContext.Provider>,
  )

describe('LoginPage', () => {
  it('ボタンを押すと Google ログインを開始する', async () => {
    const signIn = vi.fn(async () => {})
    renderLogin(auth({ signIn }), ['/login'])

    await userEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(signIn).toHaveBeenCalledOnce()
  })

  it('ログインに失敗したらエラーを表示する', async () => {
    renderLogin(auth({ signIn: async () => Promise.reject(new Error('popup closed')) }), ['/login'])

    await userEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('ログインに失敗しました')
  })

  it('ログイン状態の判定中はログインボタンを出さずローディングを表示する', () => {
    renderLogin(auth({ loading: true }), ['/login'])
    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Google でログイン' })).not.toBeInTheDocument()
  })

  it('ログイン済みなら開こうとしていた URL に戻る', () => {
    renderLogin(auth({ uid: 'u1' }), [
      { pathname: '/login', state: { from: { pathname: '/projects/1' } } },
    ])
    expect(screen.getByText('project page')).toBeInTheDocument()
  })

  it('開こうとしていた URL がなければ /projects に移る', () => {
    renderLogin(auth({ uid: 'u1' }), ['/login'])
    expect(screen.getByText('projects page')).toBeInTheDocument()
  })
})
