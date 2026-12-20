import { act, fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import { useAuth } from '@/lib/auth-context'
import { createFakeAuthService } from '../../../test/mocks/auth'
import { AuthProvider } from './AuthProvider'

const StatusProbe = () => {
  const { state, signInWithGoogle, signOut } = useAuth()
  return (
    <div>
      <p data-testid="status">
        {state.status === 'signedIn' ? `signedIn:${state.uid}` : state.status}
      </p>
      <button onClick={signInWithGoogle}>login</button>
      <button onClick={signOut}>logout</button>
    </div>
  )
}

describe('AuthProvider', () => {
  it('復元されたログイン状態を配る', async () => {
    render(
      <AuthProvider service={createFakeAuthService({ user: { uid: 'u1' } })}>
        <StatusProbe />
      </AuthProvider>,
    )

    expect(await screen.findByText('signedIn:u1')).toBeInTheDocument()
  })

  it('SDK の最初の通知が来るまでは loading を返す', () => {
    const neverNotifies = {
      ...createFakeAuthService(),
      subscribe: () => () => {},
    }
    render(
      <AuthProvider service={neverNotifies}>
        <StatusProbe />
      </AuthProvider>,
    )

    expect(screen.getByTestId('status')).toHaveTextContent('loading')
  })

  it('ログイン・ログアウトで状態が切り替わる', async () => {
    render(
      <AuthProvider service={createFakeAuthService()}>
        <StatusProbe />
      </AuthProvider>,
    )
    expect(screen.getByTestId('status')).toHaveTextContent('signedOut')

    await act(async () => {
      fireEvent.click(screen.getByText('login'))
    })
    expect(screen.getByTestId('status')).toHaveTextContent('signedIn:fake-uid')

    await act(async () => {
      fireEvent.click(screen.getByText('logout'))
    })
    expect(screen.getByTestId('status')).toHaveTextContent('signedOut')
  })

  it('AuthProvider の外で useAuth を使うとエラーになる', () => {
    expect(() => render(<StatusProbe />)).toThrow('AuthProvider')
  })
})
