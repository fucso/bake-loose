import { createContext, useContext } from 'react'

export type AuthState = {
  /** ログイン状態の判定が終わるまで true */
  loading: boolean
  /** ログイン中ユーザーの uid。未ログインなら null */
  uid: string | null
  /** 利用者がログアウトした直後なら true。以前開いていた画面へ戻さないために使う */
  signedOutByUser: boolean
  signIn: () => Promise<void>
  signOut: () => Promise<void>
}

export const AuthContext = createContext<AuthState | null>(null)

export const useAuth = (): AuthState => {
  const value = useContext(AuthContext)
  if (!value) throw new Error('useAuth は AuthProvider の内側で使う')
  return value
}
