import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient, createFakeUser } from '../../test/mocks/auth'
import RootLayout from './RootLayout'

describe('RootLayout', () => {
  it('ヘッダーにロゴのリンクとアカウントメニューを表示し、本文に子ルートを表示する', async () => {
    render(
      <AuthProvider client={createFakeAuthClient({ initialUser: createFakeUser() })}>
        <MemoryRouter>
          <Routes>
            <Route element={<RootLayout />}>
              <Route index element={<p>ページの内容</p>} />
            </Route>
          </Routes>
        </MemoryRouter>
      </AuthProvider>,
    )

    expect(await screen.findByRole('link', { name: 'bake-loose' })).toHaveAttribute('href', '/')
    expect(screen.getByRole('button', { name: 'アカウント' })).toBeInTheDocument()
    expect(screen.getByText('ページの内容')).toBeInTheDocument()
  })
})
