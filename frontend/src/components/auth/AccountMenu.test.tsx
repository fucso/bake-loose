import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient } from '../../../test/mocks/auth'
import AccountMenu from './AccountMenu'

const renderMenu = () => {
  const auth = createFakeAuthClient({ status: 'signedIn' })
  render(
    <AuthProvider client={auth.client}>
      <MemoryRouter initialEntries={['/projects']}>
        <Routes>
          <Route path="/projects" element={<AccountMenu />} />
          <Route path="/login" element={<p>ログイン画面</p>} />
        </Routes>
      </MemoryRouter>
    </AuthProvider>,
  )
  return auth
}

describe('AccountMenu', () => {
  it('初期状態ではログアウトボタンが隠れていて、開くと表示される', async () => {
    renderMenu()
    const toggle = screen.getByRole('button', { name: 'アカウントメニュー' })

    expect(toggle).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByRole('button', { name: 'ログアウト' })).not.toBeInTheDocument()

    fireEvent.click(toggle)

    expect(toggle).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByRole('button', { name: 'ログアウト' })).toBeInTheDocument()
  })

  it('ログアウトするとサインアウトして /login に移動する', async () => {
    const auth = renderMenu()

    fireEvent.click(screen.getByRole('button', { name: 'アカウントメニュー' }))
    fireEvent.click(screen.getByRole('button', { name: 'ログアウト' }))

    expect(auth.calls.signOut).toBe(1)
    expect(await screen.findByText('ログイン画面')).toBeInTheDocument()
  })
})
