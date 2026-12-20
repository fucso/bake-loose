import type { AuthClient, AuthUser } from '../../src/lib/auth'

// サインイン状態の初期値を指定できる、メモリ上だけで動く AuthClient
export const createFakeAuthClient = (initialUser: AuthUser | null = null) => {
  let user = initialUser
  const listeners = new Set<(user: AuthUser | null) => void>()
  const setUser = (next: AuthUser | null) => {
    user = next
    listeners.forEach((listener) => listener(user))
  }

  const client = {
    subscribe: (listener) => {
      listeners.add(listener)
      listener(user)
      return () => listeners.delete(listener)
    },
    signInWithGoogle: async () => setUser({ uid: 'test-user' }),
    signOut: async () => setUser(null),
  } satisfies AuthClient

  return client
}
