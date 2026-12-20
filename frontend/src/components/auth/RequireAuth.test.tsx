import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { AuthProvider } from '@/lib/auth'
import LoginPage from '@/pages/LoginPage'
import { createFakeAuthClient } from '../../../test/mocks/auth'
import RequireAuth from './RequireAuth'

const renderApp = (initialEntry: string, auth: ReturnType<typeof createFakeAuthClient>) =>
  render(
    <AuthProvider client={auth.client}>
      <MemoryRouter initialEntries={[initialEntry]}>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route element={<RequireAuth />}>
            <Route path="/projects" element={<p>プロジェクト一覧</p>} />
            <Route path="/projects/:id" element={<p>プロジェクト詳細</p>} />
          </Route>
        </Routes>
      </MemoryRouter>
    </AuthProvider>,
  )

describe('RequireAuth', () => {
  it('未ログインなら /login に飛ばされ、保護された画面は表示されない', () => {
    renderApp('/projects/1', createFakeAuthClient({ status: 'signedOut' }))

    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(screen.queryByText('プロジェクト詳細')).not.toBeInTheDocument()
  })

  it('ログイン後は最初に開こうとした URL に戻る', async () => {
    renderApp('/projects/1', createFakeAuthClient({ status: 'signedOut' }))

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByText('プロジェクト詳細')).toBeInTheDocument()
  })

  it('ログイン済みなら保護された画面を表示する', () => {
    renderApp('/projects', createFakeAuthClient({ status: 'signedIn' }))

    expect(screen.getByText('プロジェクト一覧')).toBeInTheDocument()
  })

  it('認証状態の確認中はローディングを表示し、画面もログインページも出さない', () => {
    renderApp('/projects', createFakeAuthClient({ status: 'loading' }))

    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(screen.queryByText('プロジェクト一覧')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Google でログイン' })).not.toBeInTheDocument()
  })

  it('ログイン済みで /login を開くと /projects に移動する', async () => {
    renderApp('/login', createFakeAuthClient({ status: 'signedIn' }))

    await waitFor(() => expect(screen.getByText('プロジェクト一覧')).toBeInTheDocument())
  })
})
