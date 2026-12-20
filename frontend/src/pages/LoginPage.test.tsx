import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient } from '../../test/mocks/auth'
import LoginPage from './LoginPage'

const renderPage = (auth: ReturnType<typeof createFakeAuthClient>) =>
  render(
    <AuthProvider client={auth.client}>
      <MemoryRouter initialEntries={['/login']}>
        <LoginPage />
      </MemoryRouter>
    </AuthProvider>,
  )

describe('LoginPage', () => {
  it('ボタンを押すと Google ログインが呼ばれる', async () => {
    const auth = createFakeAuthClient({ status: 'signedOut' })
    renderPage(auth)

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(auth.calls.signIn).toBe(1)
  })

  it('ログインに失敗してもクラッシュせずエラーを表示する', async () => {
    renderPage(createFakeAuthClient({ status: 'signedOut' }, { signInError: new Error('popup closed') }))

    fireEvent.click(screen.getByRole('button', { name: 'Google でログイン' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('ログインに失敗しました')
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
  })
})
