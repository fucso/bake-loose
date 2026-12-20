import { initializeApp } from 'firebase/app'
import {
  GoogleAuthProvider,
  connectAuthEmulator,
  getAuth,
  onAuthStateChanged,
  signInWithPopup,
  signOut,
} from 'firebase/auth'
import type { AuthPort } from './auth'

/**
 * Firebase Auth を AuthPort として使えるようにする。
 * `VITE_FIREBASE_AUTH_EMULATOR_HOST`（例: localhost:9099）があればエミュレーターに接続する。
 * エミュレーターは API キーを検証しないため、未設定なら仮の値を使う。
 */
export const createFirebaseAuth = (): AuthPort => {
  const app = initializeApp({
    apiKey: import.meta.env.VITE_FIREBASE_API_KEY || 'emulator-api-key',
    authDomain: import.meta.env.VITE_FIREBASE_AUTH_DOMAIN,
    projectId: import.meta.env.VITE_FIREBASE_PROJECT_ID,
  })
  const auth = getAuth(app)

  const emulatorHost = import.meta.env.VITE_FIREBASE_AUTH_EMULATOR_HOST
  if (emulatorHost) {
    connectAuthEmulator(auth, `http://${emulatorHost}`, { disableWarnings: true })
  }

  return {
    subscribe: (onChange) => onAuthStateChanged(auth, (user) => onChange(user !== null)),
    signInWithGoogle: async () => {
      await signInWithPopup(auth, new GoogleAuthProvider())
    },
    signOut: () => signOut(auth),
    getIdToken: async () => (await auth.currentUser?.getIdToken()) ?? null,
  }
}
