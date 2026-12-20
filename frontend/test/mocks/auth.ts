import type { AuthPort } from '../../src/lib/auth'

/**
 * 操作できる AuthPort のモック（Storybook からも使うため、テストフレームワークに依存しない）。
 * `signInWithGoogle` / `signOut` を呼ぶとログイン状態が切り替わり、購読者へ通知される。
 * 呼び出し回数は `calls` に記録する。
 */
export const createMockAuth = ({ signedIn = false, token = 'mock-id-token' } = {}) => {
  let current = signedIn
  const listeners = new Set<(signedIn: boolean) => void>()
  const calls = { signIn: 0, signOut: 0 }
  const set = (next: boolean) => {
    current = next
    listeners.forEach((listener) => listener(next))
  }

  const auth: AuthPort = {
    subscribe: (onChange) => {
      listeners.add(onChange)
      onChange(current)
      return () => {
        listeners.delete(onChange)
      }
    },
    signInWithGoogle: async () => {
      calls.signIn += 1
      set(true)
    },
    signOut: async () => {
      calls.signOut += 1
      set(false)
    },
    getIdToken: async () => (current ? token : null),
  }
  return { auth, calls }
}
