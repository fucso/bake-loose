import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter, Route, Routes, useNavigate } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'
import { FakeAuthProvider } from '../../../test/mocks/auth'
import LoginPage from '@/pages/LoginPage'
import RequireAuth from '@/routes/RequireAuth'
import AccountMenu from './AccountMenu'

const OpenProjectsUrl = () => {
  const navigate = useNavigate()
  return <button onClick={() => navigate('/projects')}>URLを直接開く</button>
}

const renderApp = (onSignOut = vi.fn()) =>
  render(
    <FakeAuthProvider initialStatus="signedIn" onSignOut={onSignOut}>
      <MemoryRouter initialEntries={['/projects']}>
        <OpenProjectsUrl />
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route element={<RequireAuth />}>
            <Route
              path="/projects"
              element={
                <>
                  <AccountMenu />
                  <p>プロジェクト一覧</p>
                </>
              }
            />
          </Route>
        </Routes>
      </MemoryRouter>
    </FakeAuthProvider>,
  )

const openMenu = () => fireEvent.click(screen.getByRole('button', { name: 'アカウント' }))

describe('AccountMenu', () => {
  it('開くまではログアウトが表示されず、開くとログアウトだけが表示される', async () => {
    renderApp()
    expect(screen.queryByRole('menuitem', { name: 'ログアウト' })).not.toBeInTheDocument()

    openMenu()

    expect(await screen.findAllByRole('menuitem')).toHaveLength(1)
    expect(screen.getByRole('menuitem', { name: 'ログアウト' })).toBeInTheDocument()
  })

  it('ログアウトするとサインアウトが呼ばれ /login に遷移する', async () => {
    const onSignOut = vi.fn()
    renderApp(onSignOut)

    openMenu()
    fireEvent.click(await screen.findByRole('menuitem', { name: 'ログアウト' }))

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(onSignOut).toHaveBeenCalledTimes(1)
    expect(screen.queryByText('プロジェクト一覧')).not.toBeInTheDocument()
  })

  it('ログアウト後に保護された URL を開いても前の画面は見えず /login に戻される', async () => {
    renderApp()
    openMenu()
    fireEvent.click(await screen.findByRole('menuitem', { name: 'ログアウト' }))
    await screen.findByRole('button', { name: 'Google でログイン' })

    fireEvent.click(screen.getByRole('button', { name: 'URLを直接開く' }))

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(screen.queryByText('プロジェクト一覧')).not.toBeInTheDocument()
  })
})
