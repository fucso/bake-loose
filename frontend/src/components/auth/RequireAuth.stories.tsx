import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter, Route, Routes } from 'react-router-dom'

import { createFakeAuthClient } from '../../../test/mocks/auth'
import { AuthContext, type AuthState } from '@/lib/auth'
import RequireAuth from './RequireAuth'

const withAuth = (state: AuthState) => () => (
  <AuthContext value={createFakeAuthClient(state)}>
    <MemoryRouter initialEntries={['/projects']}>
      <Routes>
        <Route path="/login" element={<p>ログイン画面に移りました</p>} />
        <Route element={<RequireAuth />}>
          <Route path="/projects" element={<p>ログイン中だけ表示される画面</p>} />
        </Route>
      </Routes>
    </MemoryRouter>
  </AuthContext>
)

const meta = {
  title: 'auth/RequireAuth',
  component: RequireAuth,
  parameters: {
    layout: 'fullscreen',
  },
  tags: ['autodocs'],
} satisfies Meta<typeof RequireAuth>

export default meta

type Story = StoryObj<typeof meta>

/** ログイン中は子ルートを表示する */
export const SignedIn: Story = {
  decorators: [withAuth({ status: 'signedIn', uid: 'user-1' })],
}

/** ログイン状態の復元中はローディングを表示する */
export const Loading: Story = {
  decorators: [withAuth({ status: 'loading' })],
}

/** 未ログインなら /login に移る */
export const SignedOut: Story = {
  decorators: [withAuth({ status: 'signedOut' })],
}
