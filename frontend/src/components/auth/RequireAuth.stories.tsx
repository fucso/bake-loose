import type { Meta, StoryObj } from '@storybook/react-vite'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'

import { createFakeAuthService } from '../../../test/mocks/auth'
import { AuthProvider } from './AuthProvider'
import { RequireAuth } from './RequireAuth'

const meta = {
  title: 'auth/RequireAuth',
  component: RequireAuth,
  parameters: {
    layout: 'centered',
  },
  tags: ['autodocs'],
} satisfies Meta<typeof RequireAuth>

export default meta

type Story = StoryObj<typeof meta>

const renderGuard = (service: ReturnType<typeof createFakeAuthService>) => {
  const router = createMemoryRouter(
    [
      { path: '/login', element: <p>/login へ移動しました</p> },
      { element: <RequireAuth />, children: [{ path: '/', element: <p>ログイン中だけ見える画面</p> }] },
    ],
    { initialEntries: ['/'] },
  )
  return (
    <AuthProvider service={service}>
      <RouterProvider router={router} />
    </AuthProvider>
  )
}

/** ログイン中は子ルートを表示する */
export const SignedIn: Story = {
  render: () => renderGuard(createFakeAuthService({ user: { uid: 'u1' } })),
}

/** 未ログインなら /login へ移る */
export const SignedOut: Story = {
  render: () => renderGuard(createFakeAuthService()),
}

/** SDK がログイン状態を復元するまでの間は読み込み中を表示する */
export const Loading: Story = {
  render: () => renderGuard({ ...createFakeAuthService(), subscribe: () => () => {} }),
}
