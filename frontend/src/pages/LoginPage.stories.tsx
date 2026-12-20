import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient } from '../../test/mocks/auth'
import LoginPage from './LoginPage'

const meta = {
  title: 'pages/LoginPage',
  component: LoginPage,
  parameters: { layout: 'fullscreen' },
  tags: ['autodocs'],
} satisfies Meta<typeof LoginPage>

export default meta

type Story = StoryObj<typeof meta>

const withClient = (options?: Parameters<typeof createFakeAuthClient>[1]): Story['decorators'] => [
  (Story) => (
    <AuthProvider client={createFakeAuthClient({ status: 'signedOut' }, options).client}>
      <MemoryRouter initialEntries={['/login']}>
        <Story />
      </MemoryRouter>
    </AuthProvider>
  ),
]

export const Default: Story = { decorators: withClient() }

/** ボタンを押すとポップアップ失敗時のエラー文言が表示される */
export const SignInFails: Story = { decorators: withClient({ signInError: new Error('popup closed') }) }
