import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'

import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthContext, type AuthState } from '@/lib/auth'
import { routes } from './router'

const renderAppAt = (path: string, initialState: AuthState) => {
  const auth = createFakeAuthClient(initialState)
  const router = createMemoryRouter(routes, { initialEntries: [path] })
  render(
    <AuthContext value={auth}>
      <RouterProvider router={router} />
    </AuthContext>,
  )
  return router
}

describe('routes', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it.each(['/', '/projects', '/projects/1', '/projects/1/trials/2', '/no-such-page'])(
    '未ログインで %s を開くと /login に移る',
    async (path) => {
      vi.stubGlobal('fetch', vi.fn())

      const router = renderAppAt(path, { status: 'signedOut' })

      expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
      expect(router.state.location.pathname).toBe('/login')
      expect(fetch).not.toHaveBeenCalled()
    },
  )

  it('ログイン後は開こうとしていた URL に戻り、ヘッダーのアカウントメニューを表示する', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => Response.json({ errors: [{ message: 'unused' }] })))

    const router = renderAppAt('/projects/1/trials/2', { status: 'signedOut' })
    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('button', { name: 'アカウントメニュー' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/projects/1/trials/2')
  })
})
