import { createContext, useContext, useSyncExternalStore } from 'react'

/** `loading` は SDK が保存済みのセッションを復元し終えるまでの間を表す */
export type AuthState =
  | { status: 'loading' }
  | { status: 'signedOut' }
  | { status: 'signedIn'; uid: string }

export type AuthClient = {
  getState: () => AuthState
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
