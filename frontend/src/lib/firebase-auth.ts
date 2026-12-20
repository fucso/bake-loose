import { initializeApp } from 'firebase/app'
import {
  connectAuthEmulator,
  getAuth,
  GoogleAuthProvider,
  onAuthStateChanged,
  signInWithPopup,
  signOut,
} from 'firebase/auth'

import type { AuthService } from './auth-service'

type FirebaseAuthEnv = {
  VITE_FIREBASE_API_KEY?: string
  VITE_FIREBASE_AUTH_DOMAIN?: string
  VITE_FIREBASE_PROJECT_ID?: string
  VITE_FIREBASE_AUTH_EMULATOR_HOST?: string
}

/** 環境変数から Firebase Auth を初期化する。エミュレーターのホストが指定されていればそこへ接続する */
export const createFirebaseAuthService = (env: FirebaseAuthEnv): AuthService => {
  const app = initializeApp({
    apiKey: env.VITE_FIREBASE_API_KEY,
    authDomain: env.VITE_FIREBASE_AUTH_DOMAIN,
    projectId: env.VITE_FIREBASE_PROJECT_ID,
  })
  const auth = getAuth(app)
  if (env.VITE_FIREBASE_AUTH_EMULATOR_HOST) {
    connectAuthEmulator(auth, `http://${env.VITE_FIREBASE_AUTH_EMULATOR_HOST}`, {
      disableWarnings: true,
    })
  }

  return {
    subscribe: (listener) =>
      onAuthStateChanged(auth, (user) => listener(user ? { uid: user.uid } : null)),
    signInWithGoogle: async () => {
      await signInWithPopup(auth, new GoogleAuthProvider())
    },
    signOut: () => signOut(auth),
    getIdToken: async () => (await auth.currentUser?.getIdToken()) ?? null,
  }
}

export const firebaseAuthService = createFirebaseAuthService(import.meta.env)
