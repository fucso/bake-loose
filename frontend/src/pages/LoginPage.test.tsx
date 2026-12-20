import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'

import { createFakeAuthClient, type FakeAuthClientOptions } from '../../test/mocks/auth'
import { AuthContext, type AuthState } from '@/lib/auth'
import LoginPage from './LoginPage'

const renderLoginPage = (
  initialState: AuthState,
  { from, ...options }: FakeAuthClientOptions & { from?: unknown } = {},
) => {
  const auth = createFakeAuthClient(initialState, options)
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      { path: '*', element: <p>ログイン後の画面</p> },
    ],
    { initialEntries: [{ pathname: '/login', state: from === undefined ? null : { from } }] },
  )
  render(
    <AuthContext value={auth}>
      <RouterProvider router={router} />
    </AuthContext>,
  )
  return { router }
}

describe('LoginPage', () => {
  it('ロゴと「Google でログイン」ボタンを表示する', () => {
    renderLoginPage({ status: 'signedOut' })

    expect(screen.getByRole('heading', { name: 'bake-loose' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeEnabled()
  })

  it('ログイン状態の復元中はボタンを押せない', () => {
    renderLoginPage({ status: 'loading' })

    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeDisabled()
  })

  it('ログインすると戻り先の URL に移る', async () => {
    const { router } = renderLoginPage({ status: 'signedOut' }, { from: '/projects/1' })

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByText('ログイン後の画面')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/projects/1')
  })

  it('ログイン済みで開くとトップに移る', async () => {
    const { router } = renderLoginPage({ status: 'signedIn', uid: 'user-1' })

    expect(await screen.findByText('ログイン後の画面')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/')
  })

  it('戻り先がアプリ外の URL ならトップに移る', async () => {
    const { router } = renderLoginPage(
      { status: 'signedIn', uid: 'user-1' },
      { from: '//evil.example.com' },
    )

    expect(await screen.findByText('ログイン後の画面')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/')
  })

  it('ログインに失敗した場合はエラーメッセージを表示し、再度押せる', async () => {
    renderLoginPage({ status: 'signedOut' }, { signInError: new Error('auth/internal-error') })

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('ログインに失敗しました')
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeEnabled()
  })
})
