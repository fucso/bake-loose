import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'

import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthContext } from '@/lib/auth'
import RootLayout from './RootLayout'

describe('RootLayout', () => {
  it('ヘッダーにロゴのリンクとアカウントメニューを表示し、子ルートを描画する', () => {
    const router = createMemoryRouter(
      [{ path: '/', element: <RootLayout />, children: [{ index: true, element: <p>子ルート</p> }] }],
      { initialEntries: ['/'] },
    )
    render(
      <AuthContext value={createFakeAuthClient({ status: 'signedIn', uid: 'user-1' })}>
        <RouterProvider router={router} />
      </AuthContext>,
    )

    expect(screen.getByRole('link', { name: 'bake-loose' })).toHaveAttribute('href', '/')
    expect(screen.getByRole('button', { name: 'アカウントメニュー' })).toBeInTheDocument()
    expect(screen.getByText('子ルート')).toBeInTheDocument()
  })
})
