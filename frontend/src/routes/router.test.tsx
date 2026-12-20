import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { RouterProvider } from 'react-router-dom'
import { createFakeAuthClient, createFakeUser } from '../../test/mocks/auth'

// 実 router.tsx は createBrowserRouter で window.location を読むので、テストごとにモジュールを読み直す
const mount = async (url: string, client: ReturnType<typeof createFakeAuthClient>) => {
  vi.resetModules()
  window.history.replaceState(null, '', url)
  const { router } = await import('./router')
  const { AuthProvider } = await import('@/lib/auth')
  render(
    <AuthProvider client={client}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )
  return router
}

describe('router', () => {
  beforeEach(() => {
    vi.stubGlobal('fetch', vi.fn(async () => Response.json({ data: { projects: [] } })))
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    vi.spyOn(console, 'error').mockImplementation(() => {})
  })

  it.each(['/nonexistent', '/projects/1/edit'])(
    '未ログインで未定義の %s を開くと /login に移り、ログイン後はその URL に戻る',
    async (url) => {
      const router = await mount(url, createFakeAuthClient())

      await waitFor(() => expect(window.location.pathname).toBe('/login'))
      expect(screen.queryByText(/404/)).not.toBeInTheDocument()

      fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

      await waitFor(() => expect(router.state.location.pathname).toBe(url))
    },
  )

  it('ログイン済みで未定義の URL を開いたときの表示は変えない', async () => {
    await mount('/nonexistent', createFakeAuthClient({ initialUser: createFakeUser() }))

    expect(await screen.findByText('404 Not Found')).toBeInTheDocument()
    expect(screen.getByText('Unexpected Application Error!')).toBeInTheDocument()
    expect(window.location.pathname).toBe('/nonexistent')
  })
})
