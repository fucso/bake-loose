import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthProvider, type AuthClient } from '@/lib/auth'
import LoginPage from './LoginPage'

const withClient = (client: AuthClient) => (Story: () => React.JSX.Element) => (
  <AuthProvider client={client}>
    <MemoryRouter initialEntries={['/login']}>
      <Story />
    </MemoryRouter>
  </AuthProvider>
)

const meta = {
  title: 'pages/LoginPage',
  component: LoginPage,
  parameters: {
    layout: 'fullscreen',
  },
} satisfies Meta<typeof LoginPage>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {
  decorators: [withClient(createFakeAuthClient())],
}

export const SignInFailed: Story = {
  decorators: [
    withClient({
      ...createFakeAuthClient(),
      signInWithGoogle: async () => {
        throw new Error('auth/popup-closed-by-user')
      },
    }),
  ],
}
