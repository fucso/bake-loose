import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'

import { AuthProvider } from '@/components/auth/AuthProvider'
import { createFakeAuthService } from '../../test/mocks/auth'
import LoginPage from './LoginPage'

const renderLogin = (
  service = createFakeAuthService(),
  entry: string | { pathname: string; state: unknown } = '/login',
) => {
  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      { path: '/projects/:id', element: <p>project detail</p> },
      { path: '/', element: <p>home</p> },
    ],
    { initialEntries: [entry] },
  )
  render(
    <AuthProvider service={service}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )
  return router
}

describe('LoginPage', () => {
  it('ロゴと「Google でログイン」ボタンだけを表示する', () => {
    renderLogin()

    expect(screen.getByRole('heading', { name: 'bake-loose' })).toBeInTheDocument()
    expect(screen.getAllByRole('button').map((b) => b.textContent)).toEqual(['Google でログイン'])
  })

  it('ボタンで Google ログインを開始する', async () => {
    const service = createFakeAuthService()
    const signIn = vi.spyOn(service, 'signInWithGoogle')
    renderLogin(service)

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))
    })

    expect(signIn).toHaveBeenCalledTimes(1)
  })

  it('ログイン後は開こうとしていた URL（クエリー込み）へ戻る', async () => {
    const router = renderLogin(createFakeAuthService(), {
      pathname: '/login',
      state: { from: { pathname: '/projects/7', search: '?tab=2', hash: '' } },
    })

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))
    })

    expect(await screen.findByText('project detail')).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/projects/7')
    expect(router.state.location.search).toBe('?tab=2')
  })

  it('戻り先がなければトップへ移る', async () => {
    renderLogin()

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))
    })

    expect(await screen.findByText('home')).toBeInTheDocument()
  })

  it('ログイン済みで開いたら、ボタンを出さずに戻り先へ移る', async () => {
    renderLogin(createFakeAuthService({ user: { uid: 'u1' } }))

    expect(await screen.findByText('home')).toBeInTheDocument()
  })

  it('ログインに失敗（ポップアップを閉じた等）したらメッセージを表示する', async () => {
    const service = createFakeAuthService()
    service.signInWithGoogle = async () => {
      throw new Error('popup closed')
    }
    renderLogin(service)

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    await waitFor(() => expect(screen.getByRole('alert')).toBeInTheDocument())
  })
})
