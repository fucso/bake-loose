import { FirebaseError, initializeApp } from 'firebase/app'
import {
  connectAuthEmulator,
  getAuth,
  GoogleAuthProvider,
  onAuthStateChanged,
  signInWithPopup,
  signOut,
} from 'firebase/auth'

import type { AuthClient, AuthState } from './auth'

// ユーザー自身がポップアップを閉じた・重ねて開いた場合は失敗として扱わない
const CANCELLED_POPUP_CODES = new Set(['auth/popup-closed-by-user', 'auth/cancelled-popup-request'])

/** 環境変数の Firebase 設定で Auth を初期化し、`AuthClient` として包む */
export const createFirebaseAuthClient = (): AuthClient => {
  const env = import.meta.env
  const emulatorHost = env.VITE_FIREBASE_AUTH_EMULATOR_HOST

  const app = initializeApp({
    // エミュレーターは apiKey の中身を検証しないが、SDK は空だと初期化に失敗するためダミーを渡す
    apiKey: env.VITE_FIREBASE_API_KEY || (emulatorHost ? 'demo-api-key' : undefined),
    authDomain: env.VITE_FIREBASE_AUTH_DOMAIN,
    projectId: env.VITE_FIREBASE_PROJECT_ID,
    appId: env.VITE_FIREBASE_APP_ID,
  })
  const auth = getAuth(app)
  if (emulatorHost) {
    connectAuthEmulator(auth, `http://${emulatorHost}`, { disableWarnings: true })
  }

  let state: AuthState = { status: 'loading' }
  const listeners = new Set<() => void>()
  onAuthStateChanged(auth, (user) => {
    state = user ? { status: 'signedIn', uid: user.uid } : { status: 'signedOut' }
    listeners.forEach((listener) => listener())
  })

  return {
    getState: () => state,
    subscribe: (onChange) => {
      listeners.add(onChange)
      return () => {
        listeners.delete(onChange)
      }
    },
    signInWithGoogle: async () => {
      try {
        await signInWithPopup(auth, new GoogleAuthProvider())
      } catch (error) {
        if (error instanceof FirebaseError && CANCELLED_POPUP_CODES.has(error.code)) {
          return
        }
        throw error
      }
    },
    signOut: () => signOut(auth),
    getIdToken: async () => (auth.currentUser ? auth.currentUser.getIdToken() : null),
  }
}
