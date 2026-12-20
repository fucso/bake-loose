import { initializeApp } from 'firebase/app'
import { connectAuthEmulator, getAuth } from 'firebase/auth'

const env = import.meta.env

const emulatorHost = env.VITE_FIREBASE_AUTH_EMULATOR_HOST

const app = initializeApp({
  // エミュレータは apiKey を検証しないが、SDK は空文字を拒否するためダミー値で埋める
  apiKey: env.VITE_FIREBASE_API_KEY || 'demo-api-key',
  // ポップアップ方式は authDomain を必須とするため、エミュレータ接続時はそのホスト名で埋める
  authDomain: env.VITE_FIREBASE_AUTH_DOMAIN || emulatorHost?.split(':')[0],
  projectId: env.VITE_FIREBASE_PROJECT_ID,
  appId: env.VITE_FIREBASE_APP_ID,
})

export const auth = getAuth(app)

if (emulatorHost) {
  connectAuthEmulator(auth, `http://${emulatorHost}`)
}
