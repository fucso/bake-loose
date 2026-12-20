import { beforeEach, describe, expect, it, vi } from 'vitest'

const firebase = vi.hoisted(() => ({
  initializeApp: vi.fn(() => ({ name: 'app' })),
  getAuth: vi.fn(() => ({ currentUser: null })),
  connectAuthEmulator: vi.fn(),
  onAuthStateChanged: vi.fn(),
  signInWithPopup: vi.fn(async () => undefined),
  signOut: vi.fn(async () => undefined),
}))

vi.mock('firebase/app', () => ({ initializeApp: firebase.initializeApp }))
vi.mock('firebase/auth', () => ({
  getAuth: firebase.getAuth,
  connectAuthEmulator: firebase.connectAuthEmulator,
  onAuthStateChanged: firebase.onAuthStateChanged,
  signInWithPopup: firebase.signInWithPopup,
  signOut: firebase.signOut,
  GoogleAuthProvider: class GoogleAuthProvider {},
}))

import { createFirebaseAuthService } from './firebase-auth'

describe('createFirebaseAuthService', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it('環境変数の設定値で Firebase を初期化する', () => {
    createFirebaseAuthService({
      VITE_FIREBASE_API_KEY: 'key',
      VITE_FIREBASE_AUTH_DOMAIN: 'example.firebaseapp.com',
      VITE_FIREBASE_PROJECT_ID: 'proj',
    })

    expect(firebase.initializeApp).toHaveBeenCalledWith({
      apiKey: 'key',
      authDomain: 'example.firebaseapp.com',
      projectId: 'proj',
    })
  })

  it('エミュレーターのホストが指定されたときだけエミュレーターに接続する', () => {
    createFirebaseAuthService({ VITE_FIREBASE_PROJECT_ID: 'proj' })
    expect(firebase.connectAuthEmulator).not.toHaveBeenCalled()

    createFirebaseAuthService({
      VITE_FIREBASE_PROJECT_ID: 'proj',
      VITE_FIREBASE_AUTH_EMULATOR_HOST: 'localhost:9099',
    })
    expect(firebase.connectAuthEmulator).toHaveBeenCalledWith(
      expect.anything(),
      'http://localhost:9099',
      { disableWarnings: true },
    )
  })

  it('ポップアップでログインし、ログアウトする', async () => {
    const service = createFirebaseAuthService({})

    await service.signInWithGoogle()
    await service.signOut()

    expect(firebase.signInWithPopup).toHaveBeenCalledTimes(1)
    expect(firebase.signOut).toHaveBeenCalledTimes(1)
  })

  it('ID トークンは SDK の現在ユーザーから取得し、未ログインなら null', async () => {
    const getIdToken = vi.fn(async () => 'sdk-token')
    firebase.getAuth.mockReturnValueOnce({ currentUser: { getIdToken } } as never)
    expect(await createFirebaseAuthService({}).getIdToken()).toBe('sdk-token')

    expect(await createFirebaseAuthService({}).getIdToken()).toBeNull()
  })

  it('SDK のユーザーを uid だけに絞って通知する', () => {
    firebase.onAuthStateChanged.mockImplementation(((
      _auth: unknown,
      cb: (user: unknown) => void,
    ) => {
      cb({ uid: 'u1', email: 'a@example.com' })
      cb(null)
      return () => {}
    }) as never)
    const listener = vi.fn()

    createFirebaseAuthService({}).subscribe(listener)

    expect(listener.mock.calls).toEqual([[{ uid: 'u1' }], [null]])
  })
})
