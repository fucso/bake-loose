import type { AuthClient, AuthState } from '../../src/lib/auth'

/** `createFakeAuthClient` のオプション */
export type FakeAuthClientOptions = {
  /** `signInWithGoogle` を呼んだときにログインするユーザーの uid */
  uid?: string
  /** ログイン中に `getIdToken` が返すトークン */
  idToken?: string
  /** 指定すると `signInWithGoogle` はログインせずにこのエラーで失敗する */
  signInError?: Error
}

/**
 * Firebase に接続せず、メモリ上でログイン状態を切り替える `AuthClient`。
 * テストや Storybook では `AuthContext` にこの Client を渡してレンダリングする。
 *
 * @example
 * const auth = createFakeAuthClient({ status: 'signedOut' })
 * render(
 *   <AuthContext value={auth}>
 *     <YourComponent />
 *   </AuthContext>,
 * )
 */
export const createFakeAuthClient = (
  initialState: AuthState,
  { uid = 'user-1', idToken = 'fake-id-token', signInError }: FakeAuthClientOptions = {},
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
      setState({ status: 'signedIn', uid })
    },
    signOut: async () => setState({ status: 'signedOut' }),
    getIdToken: async () => (state.status === 'signedIn' ? idToken : null),
    setState,
  }
}
