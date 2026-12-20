import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'
import { expect, userEvent, within } from 'storybook/test'

import { createFakeAuthService } from '../../../test/mocks/auth'
import { AccountMenu } from './AccountMenu'
import { AuthProvider } from './AuthProvider'

const meta = {
  title: 'auth/AccountMenu',
  component: AccountMenu,
  parameters: {
    layout: 'centered',
  },
  tags: ['autodocs'],
  decorators: [
    (Story) => (
      <AuthProvider service={createFakeAuthService({ user: { uid: 'u1' } })}>
        <MemoryRouter>
          <Story />
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

/** 閉じた状態。アカウントのアイコンボタンだけが見える */
export const Default: Story = {}

/** 開いた状態。中身はログアウトだけ */
export const Open: Story = {
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'アカウント' }))
    await expect(within(document.body).getByRole('menuitem', { name: 'ログアウト' })).toBeVisible()
  },
}
