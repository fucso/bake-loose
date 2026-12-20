import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'

/** 認証基盤（Firebase）への依存をここに閉じ込める。React 側はこの型だけを知る */
export type AuthPort = {
  /** ログイン状態の変化を購読する。購読直後に現在の状態が一度通知される。戻り値は購読解除 */
  subscribe: (onChange: (signedIn: boolean) => void) => () => void
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
  /** ログイン中なら有効な ID トークン、未ログインなら null。期限切れの更新は実装側が行う */
  getIdToken: () => Promise<string | null>
}

export type AuthStatus = 'loading' | 'signedOut' | 'signedIn'

type AuthContextValue = {
  status: AuthStatus
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
}

const AuthContext = createContext<AuthContextValue | null>(null)

export const AuthProvider = ({ auth, children }: { auth: AuthPort; children: ReactNode }) => {
  const [status, setStatus] = useState<AuthStatus>('loading')

  useEffect(
    () => auth.subscribe((signedIn) => setStatus(signedIn ? 'signedIn' : 'signedOut')),
    [auth],
  )

  const value = useMemo(
    () => ({ status, signInWithGoogle: auth.signInWithGoogle, signOut: auth.signOut }),
    [status, auth],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

// eslint-disable-next-line react-refresh/only-export-components
export const useAuth = (): AuthContextValue => {
  const value = useContext(AuthContext)
  if (!value) throw new Error('useAuth は AuthProvider の内側で使う')
  return value
}
