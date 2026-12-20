import { act, render, screen } from '@testing-library/react'
import type { Auth, NextOrObserver, User } from 'firebase/auth'
import { describe, expect, it, vi } from 'vitest'
import { AuthProvider } from './auth'
import { useAuth } from './auth-context'

const createFakeAuth = () => {
  let listener: (user: User | null) => void = () => {}
  const auth = {
    onAuthStateChanged: (next: NextOrObserver<User | null>) => {
      listener = next as (user: User | null) => void
      return () => {}
    },
    signOut: vi.fn(async () => listener(null)),
  }
  return { auth: auth as unknown as Auth, emit: (user: User | null) => listener(user), signOut: auth.signOut }
}

const Status = () => {
  const auth = useAuth()
  return (
    <>
      <p>{auth.status}</p>
      <button onClick={() => void auth.signOut()}>out</button>
    </>
  )
}

describe('AuthProvider', () => {
  it('Firebase の認証状態に合わせて loading / signedIn / signedOut と遷移する', () => {
    const fake = createFakeAuth()
    render(
      <AuthProvider auth={fake.auth}>
        <Status />
      </AuthProvider>,
    )
    expect(screen.getByText('loading')).toBeInTheDocument()

    act(() => fake.emit({ uid: 'u1' } as User))
    expect(screen.getByText('signedIn')).toBeInTheDocument()

    act(() => fake.emit(null))
    expect(screen.getByText('signedOut')).toBeInTheDocument()
  })

  it('signOut は Firebase のサインアウトを呼び signedOut になる', async () => {
    const fake = createFakeAuth()
    render(
      <AuthProvider auth={fake.auth}>
        <Status />
      </AuthProvider>,
    )
    act(() => fake.emit({ uid: 'u1' } as User))

    await act(async () => screen.getByRole('button', { name: 'out' }).click())

    expect(fake.signOut).toHaveBeenCalledTimes(1)
    expect(screen.getByText('signedOut')).toBeInTheDocument()
  })
})
