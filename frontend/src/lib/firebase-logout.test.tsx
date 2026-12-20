import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { expect, it, vi } from 'vitest'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { AuthProvider } from '@/lib/auth'
import RootLayout from '@/layouts/RootLayout'
import LoginPage from '@/pages/LoginPage'
import RequireAuth from '@/routes/RequireAuth'

const base64url = (value: object) => Buffer.from(JSON.stringify(value)).toString('base64url')
const fakeIdToken = (uid: string) => {
  const now = Math.floor(Date.now() / 1000)
  return `${base64url({ alg: 'none' })}.${base64url({ sub: uid, user_id: uid, iat: now, exp: now + 3600 })}.sig`
}

// 実 Firebase SDK（Auth エミュレーター宛ての fetch だけ差し替える）で、ログアウト後の戻り先が残らないことを確かめる。
// SDK の通知は signOut の resolve より後に届くので、fake クライアントでは再現できない順序を含む
it('実 Firebase SDK: ログアウト後の /login は戻り先を持たず、別ユーザーの再ログインはトップへ向かう', async () => {
  vi.stubEnv('VITE_FIREBASE_API_KEY', 'demo-api-key')
  vi.stubEnv('VITE_FIREBASE_PROJECT_ID', 'demo-bake-loose')
  vi.stubEnv('VITE_FIREBASE_AUTH_EMULATOR_HOST', 'localhost:9099')
  let signUps = 0
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: RequestInfo | URL) => {
      const url = String(input instanceof Request ? input.url : input)
      if (url.includes('accounts:signUp')) {
        signUps += 1
        const uid = `uid-${signUps}`
        return Response.json({
          idToken: fakeIdToken(uid),
          refreshToken: 'refresh-token',
          expiresIn: '3600',
          localId: uid,
        })
      }
      if (url.includes('accounts:lookup')) {
        return Response.json({ users: [{ localId: `uid-${signUps}` }] })
      }
      return Response.json({ data: {} })
    }),
  )

  const { firebaseAuthClient } = await import('@/lib/firebase')
  const { getAuth, signInAnonymously } = await import('firebase/auth')
  await signInAnonymously(getAuth())

  const router = createMemoryRouter(
    [
      { path: '/login', element: <LoginPage /> },
      {
        element: <RequireAuth />,
        children: [
          {
            path: '/',
            element: <RootLayout />,
            children: [{ path: '*', element: <p>プロジェクト画面</p> }],
          },
        ],
      },
    ],
    { initialEntries: ['/projects/secret-of-A'] },
  )
  render(
    <AuthProvider client={firebaseAuthClient}>
      <RouterProvider router={router} />
    </AuthProvider>,
  )

  fireEvent.click(await screen.findByRole('button', { name: 'アカウント' }))
  fireEvent.click(await screen.findByRole('button', { name: 'ログアウト' }))
  await waitFor(() => expect(router.state.location.pathname).toBe('/login'))
  // 通知順序の後勝ちで戻り先が付かないよう、落ち着くまで待ってから確かめる
  await new Promise((resolve) => setTimeout(resolve, 300))
  expect(router.state.location.pathname).toBe('/login')
  expect(router.state.location.state).toBeNull()

  await signInAnonymously(getAuth())
  await waitFor(() => expect(router.state.location.pathname).not.toBe('/login'))
  expect(router.state.location.pathname).toBe('/')
})
