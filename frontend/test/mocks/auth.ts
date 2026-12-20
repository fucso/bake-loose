import type { AuthService, AuthUser } from '../../src/lib/auth-service'

type FakeAuthOptions = {
  /** 初期のログイン状態。省略すると未ログイン */
  user?: AuthUser | null
  /** ログイン中に返す ID トークン */
  token?: string
}

/**
 * Firebase に接続せず、ログイン・ログアウトで状態が切り替わる AuthService。
 * `signInWithGoogle` は 'fake-uid' のユーザーでログインした状態にする。
 */
export const createFakeAuthService = ({
  user = null,
  token = 'fake-id-token',
}: FakeAuthOptions = {}): AuthService => {
  let current = user
  const listeners = new Set<(user: AuthUser | null) => void>()
  const setCurrent = (next: AuthUser | null) => {
    current = next
    listeners.forEach((listener) => listener(current))
  }

  return {
    subscribe: (listener) => {
      listeners.add(listener)
      listener(current)
      return () => {
        listeners.delete(listener)
      }
    },
    signInWithGoogle: async () => setCurrent({ uid: 'fake-uid' }),
    signOut: async () => setCurrent(null),
    getIdToken: async () => (current ? token : null),
  }
}
