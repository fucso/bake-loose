import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { FakeAuthProvider } from '../../test/mocks/auth'
import LoginPage from '../pages/LoginPage'
import RequireAuth from './RequireAuth'

const CurrentUrl = () => {
  const { pathname, search, hash } = useLocation()
  return <p data-testid="url">{`${pathname}${search}${hash}`}</p>
}

const renderApp = (initialStatus: 'loading' | 'signedOut' | 'signedIn', url: string) =>
  render(
    <FakeAuthProvider initialStatus={initialStatus}>
      <MemoryRouter initialEntries={[url]}>
        <CurrentUrl />
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route element={<RequireAuth />}>
            <Route path="/projects" element={<p>プロジェクト一覧</p>} />
            <Route path="/projects/:id" element={<p>プロジェクト詳細</p>} />
          </Route>
        </Routes>
      </MemoryRouter>
    </FakeAuthProvider>,
  )

describe('RequireAuth', () => {
  it('未ログインなら /login へリダイレクトし保護された画面を表示しない', () => {
    renderApp('signedOut', '/projects/1')

    expect(screen.getByTestId('url')).toHaveTextContent('/login')
    expect(screen.queryByText('プロジェクト詳細')).not.toBeInTheDocument()
  })

  it('ログイン後は最初に開こうとした URL を表示する', () => {
    renderApp('signedOut', '/projects/1?tab=trials#step-2')

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(screen.getByText('プロジェクト詳細')).toBeInTheDocument()
    expect(screen.getByTestId('url')).toHaveTextContent('/projects/1?tab=trials#step-2')
  })

  it('認証状態の確認中はスピナーを表示しリダイレクトしない', () => {
    renderApp('loading', '/projects')

    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(screen.getByTestId('url')).toHaveTextContent('/projects')
  })

  it('ログイン済みなら保護された画面を表示する', () => {
    renderApp('signedIn', '/projects')

    expect(screen.getByText('プロジェクト一覧')).toBeInTheDocument()
  })
})
