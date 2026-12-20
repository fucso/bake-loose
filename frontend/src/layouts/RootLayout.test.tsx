import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { AuthProvider } from '@/lib/auth'
import { createMockAuth } from '../../test/mocks/auth'
import RootLayout from './RootLayout'

describe('RootLayout', () => {
  it('ヘッダーにロゴのリンクとアカウントメニューを表示する', () => {
    render(
      <AuthProvider auth={createMockAuth({ signedIn: true }).auth}>
        <MemoryRouter>
          <RootLayout />
        </MemoryRouter>
      </AuthProvider>,
    )

    expect(screen.getByRole('link', { name: 'bake-loose' })).toHaveAttribute('href', '/')
    expect(screen.getByRole('button', { name: 'アカウント' })).toBeInTheDocument()
  })
})
