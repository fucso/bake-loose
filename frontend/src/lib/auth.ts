import { createContext, useContext, useSyncExternalStore } from 'react'

/**
 * ログイン状態。`loading` は SDK が保存済みのセッションを復元し終えるまでの間を表す。
 * GraphQL クライアントの作り直しの単位にするため、ログイン中はユーザーの uid を持つ。
 */
export type AuthState =
  | { status: 'loading' }
  | { status: 'signedOut' }
  | { status: 'signedIn'; uid: string }

/**
 * ログイン状態の唯一の持ち主。画面は `useAuth` 経由で、GraphQL クライアントは
 * `getIdToken` 経由で同じインスタンスを読む。本番の実装は `createFirebaseAuthClient`。
 */
export type AuthClient = {
  getState: () => AuthState
  /** 状態が変わるたびに `onChange` を呼ぶ。戻り値で購読を解除する */
  subscribe: (onChange: () => void) => () => void
  /** ユーザーがポップアップを閉じた場合は何もせずに解決する */
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
  /** 未ログインなら null。トークンの更新は SDK に任せる */
  getIdToken: () => Promise<string | null>
}

export const AuthContext = createContext<AuthClient | null>(null)

export const useAuthClient = (): AuthClient => {
  const client = useContext(AuthContext)
  if (!client) {
    throw new Error('useAuthClient は AuthContext の内側で呼び出してください')
  }
  return client
}

export const useAuthState = (): AuthState => {
  const client = useAuthClient()
  return useSyncExternalStore(client.subscribe, client.getState)
}
