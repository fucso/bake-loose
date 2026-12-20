import type { FirebaseOptions } from 'firebase/app'

export type FirebaseConfig = {
  options: FirebaseOptions
  /** Auth エミュレーターの `host:port`。指定時はエミュレーターへ接続する */
  authEmulatorHost?: string
}

type FirebaseEnv = Partial<
  Record<
    | 'VITE_FIREBASE_API_KEY'
    | 'VITE_FIREBASE_AUTH_DOMAIN'
    | 'VITE_FIREBASE_PROJECT_ID'
    | 'VITE_FIREBASE_APP_ID'
    | 'VITE_FIREBASE_AUTH_EMULATOR_HOST',
    string
  >
>

/**
 * 環境変数から Firebase の設定を組み立てる。
 * `signInWithPopup` は本番では `authDomain` を使うため、エミュレーター接続時以外は必須にする。
 */
export const readFirebaseConfig = (env: FirebaseEnv): FirebaseConfig => {
  const authEmulatorHost = env.VITE_FIREBASE_AUTH_EMULATOR_HOST || undefined
  const required = authEmulatorHost
    ? (['VITE_FIREBASE_API_KEY', 'VITE_FIREBASE_PROJECT_ID'] as const)
    : (['VITE_FIREBASE_API_KEY', 'VITE_FIREBASE_AUTH_DOMAIN', 'VITE_FIREBASE_PROJECT_ID'] as const)
  const missing = required.filter((name) => !env[name])
  if (missing.length > 0) {
    throw new Error(`Firebase の環境変数が未設定です: ${missing.join(', ')}`)
  }

  return {
    options: {
      apiKey: env.VITE_FIREBASE_API_KEY,
      authDomain: env.VITE_FIREBASE_AUTH_DOMAIN || undefined,
      projectId: env.VITE_FIREBASE_PROJECT_ID,
      appId: env.VITE_FIREBASE_APP_ID || undefined,
    },
    authEmulatorHost,
  }
}
