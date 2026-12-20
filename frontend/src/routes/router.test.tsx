import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { Provider } from 'urql'
import { describe, expect, it } from 'vitest'
import { AuthProvider } from '@/lib/auth'
import { createMockClient } from '../../test/mocks/urql'
import { createMockAuth } from '../../test/mocks/auth'
import { routes } from './router'

const renderApp = (url: string, signedIn: boolean) => {
  const { auth } = createMockAuth({ signedIn })
  const router = createMemoryRouter(routes, { initialEntries: [url] })
  render(
    <AuthProvider auth={auth}>
      <Provider value={createMockClient({ Projects: { projects: [{ id: '1', name: 'ピザ生地研究' }] } })}>
        <RouterProvider router={router} />
      </Provider>
    </AuthProvider>,
  )
  return router
}

describe('ルーティングと認証', () => {
  it('未ログインで任意の URL を開くと /login に移り、ログイン後にその URL へ戻る', async () => {
    const router = renderApp('/projects?sort=new', false)

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login')
    })
    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => {
      expect(screen.getByText('ピザ生地研究')).toBeInTheDocument()
    })
    expect(router.state.location.pathname + router.state.location.search).toBe(
      '/projects?sort=new',
    )
  })

  it('ログイン中は /login を開いてもプロジェクト一覧に移る', async () => {
    renderApp('/login', true)

    await waitFor(() => {
      expect(screen.getByText('ピザ生地研究')).toBeInTheDocument()
    })
  })

  it('ログアウトすると /login に移り、戻る操作でもログイン前の画面には戻れない', async () => {
    const router = renderApp('/projects', true)
    await waitFor(() => {
      expect(screen.getByText('ピザ生地研究')).toBeInTheDocument()
    })

    fireEvent.click(screen.getByRole('button', { name: 'アカウント' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'ログアウト' }))
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login')
    })

    await act(async () => {
      await router.navigate(-1)
    })
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login')
    })
    expect(screen.queryByText('ピザ生地研究')).not.toBeInTheDocument()
  })
})
