import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'

export type AuthUser = {
  uid: string
  /** ID トークンを返す。期限切れの更新は実装側（Firebase SDK）が行う */
  getIdToken: () => Promise<string>
}

/** 認証プロバイダー（Firebase）との境界。画面とテストはこの型だけに依存する */
export type AuthClient = {
  /** ログイン状態の変化を購読する。登録直後に現在の状態を1回通知し、戻り値で購読を解除する */
  onUserChange: (listener: (user: AuthUser | null) => void) => () => void
  /** Google ログインのポップアップを開く。ユーザーが閉じた場合は何もせず解決する */
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
}

export type AuthState =
  | { status: 'loading' }
  | { status: 'signedOut' }
  | { status: 'signedIn'; user: AuthUser }

type AuthContextValue = {
  state: AuthState
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
}

const AuthContext = createContext<AuthContextValue | null>(null)

export const AuthProvider = ({ client, children }: { client: AuthClient; children: ReactNode }) => {
  const [state, setState] = useState<AuthState>({ status: 'loading' })

  useEffect(
    () =>
      client.onUserChange((user) =>
        setState(user ? { status: 'signedIn', user } : { status: 'signedOut' }),
      ),
    [client],
  )

  const value = useMemo(
    () => ({
      state,
      signInWithGoogle: () => client.signInWithGoogle(),
      signOut: () => client.signOut(),
    }),
    [state, client],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

// eslint-disable-next-line react-refresh/only-export-components
export const useAuth = (): AuthContextValue => {
  const value = useContext(AuthContext)
  if (!value) {
    throw new Error('useAuth は AuthProvider の内側で使う')
  }
  return value
}
