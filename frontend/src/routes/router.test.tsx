import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { Provider } from 'urql'
import { describe, expect, it } from 'vitest'

import { AuthProvider } from '@/components/auth/AuthProvider'
import { createFakeAuthService } from '../../test/mocks/auth'
import { createMockClient } from '../../test/mocks/urql'
import { routes } from './router'

const renderApp = (initialPath: string) => {
  const router = createMemoryRouter(routes, { initialEntries: [initialPath] })
  render(
    <AuthProvider service={createFakeAuthService()}>
      <Provider value={createMockClient({ Projects: { projects: [{ id: '1', name: 'ピザ生地研究' }] } })}>
        <RouterProvider router={router} />
      </Provider>
    </AuthProvider>,
  )
  return router
}

const clickLogin = () =>
  act(async () => {
    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))
  })

describe('認証つきルーティング', () => {
  it('未ログインで任意の URL を開くと /login に移り、ログイン後にその URL へ戻る', async () => {
    const router = renderApp('/projects')

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
    expect(screen.queryByText('ピザ生地研究')).not.toBeInTheDocument()

    await clickLogin()

    expect(await screen.findByText('ピザ生地研究')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/projects')
  })

  it('未ログインで未定義の URL を開いても /login に移る', async () => {
    const router = renderApp('/no-such-page')

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
  })

  it('ログアウトすると /login に移り、戻る操作でもログイン前の画面は表示されない', async () => {
    const router = renderApp('/projects')
    await screen.findByRole('button', { name: 'Google でログイン' })
    await clickLogin()
    await screen.findByText('ピザ生地研究')

    fireEvent.click(screen.getByRole('button', { name: 'アカウント' }))
    await act(async () => {
      fireEvent.click(await screen.findByRole('menuitem', { name: 'ログアウト' }))
    })

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(screen.queryByText('ピザ生地研究')).not.toBeInTheDocument()

    await act(async () => {
      await router.navigate(-1)
    })

    expect(screen.queryByText('ピザ生地研究')).not.toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
  })
})
