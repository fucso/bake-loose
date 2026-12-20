import type { Meta, StoryObj } from '@storybook/react-vite'
import { expect, userEvent, within } from 'storybook/test'
import { MemoryRouter } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient } from '../../test/mocks/auth'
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
      <AuthProvider client={createFakeAuthClient()}>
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

/** ポップアップでのログインに失敗した場合、エラーを表示してもう一度試せる */
export const SignInFailed: Story = {
  decorators: [
    (Story) => (
      <AuthProvider
        client={{
          ...createFakeAuthClient(),
          signInWithGoogle: async () => {
            throw new Error('popup blocked')
          },
        }}
      >
        <MemoryRouter initialEntries={['/login']}>
          <Story />
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await userEvent.click(await canvas.findByRole('button', { name: 'Google でログイン' }))
    await expect(await canvas.findByRole('alert')).toBeInTheDocument()
  },
}
