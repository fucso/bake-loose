import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthProvider, type AuthClient } from '@/lib/auth'
import LoginPage from './LoginPage'

const renderLogin = (client: AuthClient) =>
  render(
    <AuthProvider client={client}>
      <MemoryRouter initialEntries={['/login']}>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route path="/projects" element={<p>プロジェクト一覧</p>} />
        </Routes>
      </MemoryRouter>
    </AuthProvider>,
  )

describe('LoginPage', () => {
  it('ロゴと Google ログインボタンだけを表示する', async () => {
    renderLogin(createFakeAuthClient())

    expect(await screen.findByText('bake-loose')).toBeInTheDocument()
    expect(screen.getAllByRole('button')).toHaveLength(1)
    expect(screen.queryByRole('link')).not.toBeInTheDocument()
  })

  it('ログイン成功後は /projects に遷移する', async () => {
    renderLogin(createFakeAuthClient())

    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => {
      expect(screen.getByText('プロジェクト一覧')).toBeInTheDocument()
    })
  })

  it('ポップアップが失敗したらエラーを表示する', async () => {
    const client = {
      ...createFakeAuthClient(),
      signInWithGoogle: async () => {
        throw new Error('auth/popup-closed-by-user')
      },
    }
    renderLogin(client)

    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('ログインに失敗しました')
  })
})
