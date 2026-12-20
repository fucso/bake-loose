import type { Meta, StoryObj } from '@storybook/react-vite'
import { expect, userEvent, within } from 'storybook/test'
import { MemoryRouter } from 'react-router-dom'

import { createFakeAuthClient } from '../../../test/mocks/auth'
import { AuthProvider } from '@/lib/auth'
import AccountMenu from './AccountMenu'

const meta = {
  title: 'account/AccountMenu',
  component: AccountMenu,
  parameters: {
    layout: 'centered',
  },
  tags: ['autodocs'],
  decorators: [
    (Story) => (
      <AuthProvider client={createFakeAuthClient({ uid: 'story-user' })}>
        <MemoryRouter>
          <div className="h-32 w-64 text-right">
            <Story />
          </div>
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

export const Closed: Story = {}

export const Open: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await userEvent.click(canvas.getByRole('button', { name: 'アカウントメニュー' }))
    await expect(canvas.getByRole('button', { name: 'ログアウト' })).toBeInTheDocument()
  },
}
