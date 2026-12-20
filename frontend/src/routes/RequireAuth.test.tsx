import { render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthProvider } from '@/lib/auth'
import LoginPage from '@/pages/LoginPage'
import RequireAuth from './RequireAuth'
import { fireEvent } from '@testing-library/react'

const renderApp = (client: ReturnType<typeof createFakeAuthClient>, path: string) =>
  render(
    <AuthProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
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
  it('未ログインなら /login に遷移し、保護された画面を表示しない', async () => {
    renderApp(createFakeAuthClient(), '/projects/1')

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(screen.queryByText('プロジェクト詳細')).not.toBeInTheDocument()
  })

  it('ログイン後は元々開こうとした URL に戻る', async () => {
    renderApp(createFakeAuthClient(), '/projects/1')

    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => {
      expect(screen.getByText('プロジェクト詳細')).toBeInTheDocument()
    })
  })

  it('ログイン済みなら保護された画面を表示する', async () => {
    renderApp(createFakeAuthClient({ uid: 'u1' }), '/projects')

    expect(await screen.findByText('プロジェクト一覧')).toBeInTheDocument()
  })
})
