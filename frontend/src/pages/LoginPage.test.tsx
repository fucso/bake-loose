import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { MemoryRouter } from 'react-router-dom'
import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient, createFakeUser } from '../../test/mocks/auth'
import LoginPage from './LoginPage'

const renderLoginPage = (client: ReturnType<typeof createFakeAuthClient>) =>
  render(
    <AuthProvider client={client}>
      <MemoryRouter initialEntries={['/login']}>
        <LoginPage />
      </MemoryRouter>
    </AuthProvider>,
  )

describe('LoginPage', () => {
  it('ロゴと Google でログインのボタンだけを表示する', async () => {
    renderLoginPage(createFakeAuthClient())

    expect(await screen.findByRole('heading', { name: 'bake-loose' })).toBeInTheDocument()
    expect(screen.getAllByRole('button')).toHaveLength(1)
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeEnabled()
  })

  it('ログインに失敗するとエラーを表示し、再度ボタンを押せる', async () => {
    const client = {
      ...createFakeAuthClient(),
      signInWithGoogle: async () => {
        throw new Error('network')
      },
    }
    renderLoginPage(client)

    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('ログインに失敗しました')
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeEnabled()
  })

  it('ログイン済みでは /login を表示せずトップへ移る', async () => {
    renderLoginPage(createFakeAuthClient({ initialUser: createFakeUser() }))

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Google でログイン' })).not.toBeInTheDocument()
    })
  })
})
