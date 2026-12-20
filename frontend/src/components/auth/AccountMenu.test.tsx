import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { AuthProvider } from '@/lib/auth'
import RootLayout from '@/layouts/RootLayout'
import LoginPage from '@/pages/LoginPage'
import RequireAuth from '@/routes/RequireAuth'
import { createFakeAuthClient, createFakeUser } from '../../../test/mocks/auth'

const renderApp = (client: ReturnType<typeof createFakeAuthClient>, url = '/projects/1') => {
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      {
        element: <RequireAuth />,
        children: [
          {
            path: '/',
            element: <RootLayout />,
            children: [{ path: '*', element: <p>プロジェクト画面</p> }],
          },
        ],
      },
    ],
    { initialEntries: [url] },
  )
  render(
    <AuthProvider client={client}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )
  return router
}

describe('AccountMenu', () => {
  it('閉じている間はログアウトボタンを出さず、開くと中にログアウトボタンだけがある', async () => {
    renderApp(createFakeAuthClient({ initialUser: createFakeUser() }))

    const trigger = await screen.findByRole('button', { name: 'アカウント' })
    expect(screen.queryByRole('button', { name: 'ログアウト' })).not.toBeInTheDocument()

    fireEvent.click(trigger)

    expect(await screen.findByRole('button', { name: 'ログアウト' })).toBeInTheDocument()
    expect(screen.getAllByRole('button').map((b) => b.textContent)).toEqual([
      'アカウント',
      'ログアウト',
    ])
  })

  it('ログアウトすると /login に移り、ログイン前の画面には戻れず、再ログインはトップへ向かう', async () => {
    const router = renderApp(createFakeAuthClient({ initialUser: createFakeUser() }))

    fireEvent.click(await screen.findByRole('button', { name: 'アカウント' }))
    fireEvent.click(await screen.findByRole('button', { name: 'ログアウト' }))

    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    // ログアウトの通知は signOut の resolve より後に届くので、その後に戻り先が付かないことまで待って確かめる
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(router.state.location.pathname).toBe('/login')
    expect(router.state.location.state).toBeNull()
    expect(screen.queryByText('プロジェクト画面')).not.toBeInTheDocument()

    await router.navigate('/projects/1')
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    expect(screen.queryByText('プロジェクト画面')).not.toBeInTheDocument()
  })

  it('ログアウト後に再ログインすると、ログアウト前の画面ではなくトップへ向かう', async () => {
    const router = renderApp(createFakeAuthClient({ initialUser: createFakeUser() }))

    fireEvent.click(await screen.findByRole('button', { name: 'アカウント' }))
    fireEvent.click(await screen.findByRole('button', { name: 'ログアウト' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('button', { name: 'アカウント' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/')
  })

  it('ログアウトに失敗したらその場でエラーを表示し、画面を移さない', async () => {
    const client = {
      ...createFakeAuthClient({ initialUser: createFakeUser() }),
      signOut: async () => {
        throw new Error('network')
      },
    }
    const router = renderApp(client)

    fireEvent.click(await screen.findByRole('button', { name: 'アカウント' }))
    fireEvent.click(await screen.findByRole('button', { name: 'ログアウト' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('ログアウトに失敗しました')
    expect(router.state.location.pathname).toBe('/projects/1')
  })
})
