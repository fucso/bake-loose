import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'
import { userEvent, within } from 'storybook/test'

import { AuthProvider } from '@/components/auth/AuthProvider'
import { createFakeAuthService } from '../../test/mocks/auth'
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
      <AuthProvider service={createFakeAuthService()}>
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

/** ポップアップを閉じる等でログインに失敗した場合 */
export const LoginFailed: Story = {
  decorators: [
    (Story) => {
      const service = createFakeAuthService()
      service.signInWithGoogle = async () => {
        throw new Error('popup closed')
      }
      return (
        <AuthProvider service={service}>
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
