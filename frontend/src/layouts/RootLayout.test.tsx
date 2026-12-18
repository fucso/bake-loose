import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'

import { AuthContext } from '@/auth/auth-context'
import RootLayout from './RootLayout'

describe('RootLayout', () => {
  it('メニューのログアウトで signOut が呼ばれる', async () => {
    const signOut = vi.fn(async () => {})
    render(
      <AuthContext.Provider value={{ loading: false, uid: 'u1', signedOutByUser: false, signIn: async () => {}, signOut }}>
        <MemoryRouter initialEntries={['/projects']}>
          <Routes>
            <Route element={<RootLayout />}>
              <Route path="/projects" element={<p>projects page</p>} />
            </Route>
          </Routes>
        </MemoryRouter>
      </AuthContext.Provider>,
    )

    await userEvent.click(screen.getByRole('button', { name: 'アカウント' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'ログアウト' }))

    expect(signOut).toHaveBeenCalledOnce()
  })
})
