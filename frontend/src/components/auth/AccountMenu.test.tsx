import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { AuthProvider } from '@/lib/auth'
import { createMockAuth } from '../../../test/mocks/auth'
import AccountMenu from './AccountMenu'

const renderMenu = () => {
  const { auth, calls } = createMockAuth({ signedIn: true })
  render(
    <AuthProvider auth={auth}>
      <MemoryRouter initialEntries={['/projects']}>
        <Routes>
          <Route path="/projects" element={<AccountMenu />} />
          <Route path="/login" element={<p>ログイン画面</p>} />
        </Routes>
      </MemoryRouter>
    </AuthProvider>,
  )
  return calls
}

describe('AccountMenu', () => {
  it('閉じた状態ではログアウトボタンが見えず、開くとログアウトだけが表示される', () => {
    renderMenu()

    expect(screen.queryByRole('menuitem', { name: 'ログアウト' })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'アカウント' }))

    expect(screen.getAllByRole('menuitem')).toHaveLength(1)
    expect(screen.getByRole('menuitem', { name: 'ログアウト' })).toBeInTheDocument()
  })

  it('ログアウトを選ぶとログアウトして /login に移る', async () => {
    const calls = renderMenu()

    fireEvent.click(screen.getByRole('button', { name: 'アカウント' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'ログアウト' }))

    await waitFor(() => {
      expect(screen.getByText('ログイン画面')).toBeInTheDocument()
    })
    expect(calls.signOut).toBe(1)
  })
})
