import type { AuthClient, AuthState } from '@/lib/auth'

/**
 * Firebase を使わずに認証状態を操作できる偽の AuthClient。
 * `signInWithGoogle` / `signOut` は呼び出しを記録し、成功すると状態を切り替える。
 */
export const createFakeAuthClient = (
  initial: AuthState,
  { signInError }: { signInError?: Error } = {},
) => {
  let state = initial
  const listeners = new Set<(state: AuthState) => void>()
  const set = (next: AuthState) => {
    state = next
    listeners.forEach((l) => l(next))
  }

  const calls = { signIn: 0, signOut: 0 }
  const client: AuthClient = {
    subscribe: (listener) => {
      listeners.add(listener)
      listener(state)
      return () => listeners.delete(listener)
    },
    signInWithGoogle: async () => {
      calls.signIn++
      if (signInError) throw signInError
      set({ status: 'signedIn' })
    },
    signOut: async () => {
      calls.signOut++
      set({ status: 'signedOut' })
    },
  }
  return { client, calls, set }
}
