import { afterEach, describe, expect, it, vi } from 'vitest'

const initializeApp = vi.hoisted(() => vi.fn(() => ({})))

vi.mock('firebase/app', () => ({ initializeApp, FirebaseError: class extends Error {} }))
vi.mock('firebase/auth', () => ({
  connectAuthEmulator: vi.fn(),
  getAuth: vi.fn(() => ({})),
  GoogleAuthProvider: class {},
  onAuthStateChanged: vi.fn(),
  signInWithPopup: vi.fn(),
  signOut: vi.fn(),
}))

describe('createFirebaseAuthClient', () => {
  afterEach(() => {
    vi.unstubAllEnvs()
    initializeApp.mockClear()
  })

  it('エミュレーター接続時は authDomain を省略しても、ポップアップが開ける設定で初期化する', async () => {
    vi.stubEnv('VITE_FIREBASE_AUTH_EMULATOR_HOST', 'localhost:9099')
    vi.stubEnv('VITE_FIREBASE_AUTH_DOMAIN', '')
    const { createFirebaseAuthClient } = await import('./firebase-auth')

    createFirebaseAuthClient()

    expect(initializeApp).toHaveBeenCalledWith(
      expect.objectContaining({ authDomain: expect.stringMatching(/\S/) }),
    )
  })
})
