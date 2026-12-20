import type { AuthClient, AuthState } from '../../src/lib/auth'

export type FakeAuthClientOptions = {
  signInUid?: string
  idToken?: string
  signInError?: Error
}

export const createFakeAuthClient = (
  initialState: AuthState,
  { signInUid = 'user-1', idToken = 'fake-id-token', signInError }: FakeAuthClientOptions = {},
): AuthClient & { setState: (state: AuthState) => void } => {
  let state = initialState
  const listeners = new Set<() => void>()
  const setState = (next: AuthState) => {
    state = next
    listeners.forEach((listener) => listener())
  }

  return {
    getState: () => state,
    subscribe: (onChange) => {
      listeners.add(onChange)
      return () => {
        listeners.delete(onChange)
      }
    },
    signInWithGoogle: async () => {
      if (signInError) {
        throw signInError
      }
      setState({ status: 'signedIn', uid: signInUid })
    },
    signOut: async () => setState({ status: 'signedOut' }),
    getIdToken: async () => (state.status === 'signedIn' ? idToken : null),
    setState,
  }
}
