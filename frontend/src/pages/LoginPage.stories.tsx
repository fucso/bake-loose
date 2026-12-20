import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { createFakeAuthClient, type FakeAuthClientOptions } from '../../test/mocks/auth'
import { AuthContext, type AuthState } from '@/lib/auth'
import LoginPage from './LoginPage'

const withAuth =
  (state: AuthState, options?: FakeAuthClientOptions) => (Story: () => React.ReactElement) => (
    <AuthContext value={createFakeAuthClient(state, options)}>
      <MemoryRouter initialEntries={['/login']}>
        <Story />
      </MemoryRouter>
    </AuthContext>
  )

const meta = {
  title: 'pages/LoginPage',
  component: LoginPage,
  parameters: {
    layout: 'fullscreen',
  },
  tags: ['autodocs'],
} satisfies Meta<typeof LoginPage>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {
  decorators: [withAuth({ status: 'signedOut' })],
}

/** ログイン状態の復元中は、ボタンを押せない */
export const Loading: Story = {
  decorators: [withAuth({ status: 'loading' })],
}

/** ログインに失敗した場合、ボタンの下にエラーメッセージを表示する（ボタンを押すと表示される） */
export const SignInError: Story = {
  decorators: [withAuth({ status: 'signedOut' }, { signInError: new Error('auth/internal-error') })],
}
