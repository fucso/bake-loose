import type { AuthClient, AuthUser } from '../../src/lib/auth'

/**
 * テストと Storybook 用の AuthClient。`initialUser` が `null` なら未ログイン状態で始まる。
 * `signInWithGoogle` は `signInUser` のユーザーでログイン状態にし、`signOut` は未ログイン状態にする。
 */
export const createFakeAuthClient = ({
  initialUser = null,
  signInUser = createFakeUser(),
}: { initialUser?: AuthUser | null; signInUser?: AuthUser } = {}) => {
  let current = initialUser
  const listeners = new Set<(user: AuthUser | null) => void>()
  const setUser = (user: AuthUser | null) => {
    current = user
    listeners.forEach((listener) => listener(user))
  }

  const client = {
    onUserChange: (listener) => {
      listeners.add(listener)
      listener(current)
      return () => {
        listeners.delete(listener)
      }
    },
    signInWithGoogle: async () => setUser(signInUser),
    signOut: async () => setUser(null),
  } satisfies AuthClient

  return client
}

export const createFakeUser = (token = 'test-id-token'): AuthUser => ({
  uid: 'user-1',
  getIdToken: async () => token,
})
