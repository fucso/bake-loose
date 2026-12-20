import type { Meta, StoryObj } from '@storybook/react-vite'
import { expect, userEvent, within } from 'storybook/test'
import { MemoryRouter } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createMockAuth } from '../../../test/mocks/auth'
import AccountMenu from './AccountMenu'

const meta = {
  title: 'auth/AccountMenu',
  component: AccountMenu,
  parameters: {
    layout: 'centered',
  },
  tags: ['autodocs'],
  decorators: [
    (Story) => (
      <AuthProvider auth={createMockAuth({ signedIn: true }).auth}>
        <MemoryRouter>
          <Story />
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

export const Closed: Story = {}

/** 開くと、ログアウトボタンだけが表示される */
export const Open: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await userEvent.click(canvas.getByRole('button', { name: 'アカウント' }))
    await expect(
      await within(document.body).findByRole('menuitem', { name: 'ログアウト' }),
    ).toBeInTheDocument()
  },
}
