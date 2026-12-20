import { render, screen } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { describe, expect, it } from 'vitest'

import { AuthProvider } from '@/components/auth/AuthProvider'
import { createFakeAuthService } from '../../test/mocks/auth'
import RootLayout from './RootLayout'

describe('RootLayout', () => {
  it('ヘッダーにロゴのリンクとアカウントメニューを表示し、本文に子ルートを表示する', () => {
    const router = createMemoryRouter(
      [{ path: '/', element: <RootLayout />, children: [{ index: true, element: <p>body</p> }] }],
      { initialEntries: ['/'] },
    )
    render(
      <AuthProvider service={createFakeAuthService({ user: { uid: 'u1' } })}>
        <RouterProvider router={router} />
      </AuthProvider>,
    )

    expect(screen.getByRole('link', { name: 'bake-loose' })).toHaveAttribute('href', '/')
    expect(screen.getByRole('button', { name: 'アカウント' })).toBeInTheDocument()
    expect(screen.getByText('body')).toBeInTheDocument()
  })
})
