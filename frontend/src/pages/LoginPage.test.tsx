import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'
import { FakeAuthProvider } from '../../test/mocks/auth'
import { AuthContext } from '../lib/auth-context'
import LoginPage from './LoginPage'

const renderLoginPage = (props: { initialStatus?: 'loading' | 'signedOut' | 'signedIn'; onSignIn?: () => void } = {}) =>
  render(
    <FakeAuthProvider {...props}>
      <MemoryRouter initialEntries={['/login']}>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route path="/projects" element={<p>プロジェクト一覧</p>} />
        </Routes>
      </MemoryRouter>
    </FakeAuthProvider>,
  )

describe('LoginPage', () => {
  it('ロゴと Google でログインボタンだけを表示する', () => {
    renderLoginPage()

    expect(screen.getByRole('heading', { name: 'bake-loose' })).toBeInTheDocument()
    expect(screen.getAllByRole('button')).toHaveLength(1)
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
  })

  it('ボタンをクリックするとサインインが呼ばれる', () => {
    const onSignIn = vi.fn()
    renderLoginPage({ onSignIn })

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(onSignIn).toHaveBeenCalledTimes(1)
  })

  it('ログイン済みなら遷移元がなくてもプロジェクト一覧へ移動する', () => {
    renderLoginPage({ initialStatus: 'signedIn' })

    expect(screen.getByText('プロジェクト一覧')).toBeInTheDocument()
  })

  it('認証状態の確認中はログインボタンを表示しない', () => {
    renderLoginPage({ initialStatus: 'loading' })

    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    expect(screen.getByRole('status')).toBeInTheDocument()
  })
})

describe('LoginPage のサインイン失敗', () => {
  const renderWithFailingSignIn = () =>
    render(
      <AuthContext.Provider
        value={{
          status: 'signedOut',
          signIn: () => Promise.reject(new Error('auth/popup-blocked')),
          signOut: async () => {},
        }}
      >
        <MemoryRouter initialEntries={['/login']}>
          <LoginPage />
        </MemoryRouter>
      </AuthContext.Provider>,
    )

  it('サインインが失敗するとエラーメッセージを表示する', async () => {
    renderWithFailingSignIn()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('ログインに失敗しました')
  })
})
