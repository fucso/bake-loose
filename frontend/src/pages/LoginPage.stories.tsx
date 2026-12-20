import type { Meta, StoryObj } from '@storybook/react-vite'
import { userEvent, within } from 'storybook/test'
import { MemoryRouter } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createMockAuth } from '../../test/mocks/auth'
import LoginPage from './LoginPage'

const meta = {
  title: 'pages/LoginPage',
  component: LoginPage,
  parameters: {
    layout: 'fullscreen',
  },
  tags: ['autodocs'],
  decorators: [
    (Story) => (
      <AuthProvider auth={createMockAuth().auth}>
        <MemoryRouter initialEntries={['/login']}>
          <Story />
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
} satisfies Meta<typeof LoginPage>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}

/** ポップアップが閉じられるなどでログインに失敗した場合、エラーが表示される */
export const SignInFailed: Story = {
  decorators: [
    (Story) => {
      const { auth } = createMockAuth()
      auth.signInWithGoogle = async () => {
        throw new Error('popup closed')
      }
      return (
        <AuthProvider auth={auth}>
          <MemoryRouter initialEntries={['/login']}>
            <Story />
          </MemoryRouter>
        </AuthProvider>
      )
    },
  ],
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'Google でログイン' }))
  },
}
