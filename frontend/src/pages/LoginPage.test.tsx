import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { AuthProvider, type AuthPort } from '@/lib/auth'
import { createMockAuth } from '../../test/mocks/auth'
import LoginPage from './LoginPage'

const renderLogin = (auth: AuthPort, from?: string) =>
  render(
    <AuthProvider auth={auth}>
      <MemoryRouter initialEntries={[{ pathname: '/login', state: from ? { from } : null }]}>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route path="/projects" element={<p>プロジェクト一覧</p>} />
          <Route path="/projects/1" element={<p>プロジェクト詳細</p>} />
        </Routes>
      </MemoryRouter>
    </AuthProvider>,
  )

describe('LoginPage', () => {
  it('ロゴと「Google でログイン」ボタンを表示する', () => {
    renderLogin(createMockAuth().auth)

    expect(screen.getByRole('heading', { name: 'bake-loose' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
  })

  it('ログインすると、開こうとしていた URL に戻る', async () => {
    const { auth, calls } = createMockAuth()
    renderLogin(auth, '/projects/1')

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => {
      expect(screen.getByText('プロジェクト詳細')).toBeInTheDocument()
    })
    expect(calls.signIn).toBe(1)
  })

  it('戻り先がなければ /projects に移る', async () => {
    renderLogin(createMockAuth().auth)

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => {
      expect(screen.getByText('プロジェクト一覧')).toBeInTheDocument()
    })
  })

  it('ログインに失敗したらエラーを表示し、ボタンは押し直せる', async () => {
    const { auth } = createMockAuth()
    const failing: AuthPort = {
      ...auth,
      signInWithGoogle: async () => {
        throw new Error('popup closed')
      },
    }
    renderLogin(failing)

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => {
      expect(screen.getByRole('alert')).toHaveTextContent('ログインに失敗しました')
    })
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeEnabled()
  })
})
