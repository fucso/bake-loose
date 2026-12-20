import type { AuthClient, AuthState } from '@/lib/auth-context'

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
