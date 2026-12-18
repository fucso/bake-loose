import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { AuthContext } from '@/auth/auth-context'
import LoginPage from './LoginPage'

const meta = {
  title: 'pages/LoginPage',
  component: LoginPage,
  parameters: { layout: 'fullscreen' },
  tags: ['autodocs'],
} satisfies Meta<typeof LoginPage>

export default meta

type Story = StoryObj<typeof meta>

const withAuth = (signIn: () => Promise<void>): Story['decorators'] => [
  (Story) => (
    <AuthContext.Provider value={{ loading: false, uid: null, signedOutByUser: false, signIn, signOut: async () => {} }}>
      <MemoryRouter initialEntries={['/login']}>
        <Story />
      </MemoryRouter>
    </AuthContext.Provider>
  ),
]

export const Default: Story = {
  decorators: withAuth(async () => {}),
}

export const SignInFailed: Story = {
  decorators: withAuth(() => Promise.reject(new Error('popup closed'))),
  play: async ({ canvasElement }) => {
    canvasElement.querySelector('button')?.click()
  },
}
