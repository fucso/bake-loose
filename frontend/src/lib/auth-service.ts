export type AuthUser = { uid: string }

/**
 * 認証基盤（Firebase Authentication）への窓口。
 * 画面は Firebase SDK を直接知らず、この型だけに依存する（テスト・Storybook では差し替える）。
 */
export type AuthService = {
  /** ログイン状態の変化を購読する。初回は復元結果（ログイン中 or null）で必ず1回呼ばれる */
  subscribe: (listener: (user: AuthUser | null) => void) => () => void
  /** Google アカウントのポップアップでログインする */
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
  /** 現在の ID トークン。期限切れの更新は SDK が行う。未ログインなら null */
  getIdToken: () => Promise<string | null>
}
