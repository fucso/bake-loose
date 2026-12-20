import type { Meta, StoryObj } from '@storybook/react-vite'
import { expect, userEvent, within } from 'storybook/test'
import { MemoryRouter } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient, createFakeUser } from '../../../test/mocks/auth'
import { AccountMenu } from './AccountMenu'

const meta = {
  title: 'auth/AccountMenu',
  component: AccountMenu,
  parameters: {
    layout: 'centered',
  },
  tags: ['autodocs'],
  decorators: [
    (Story) => (
      <AuthProvider client={createFakeAuthClient({ initialUser: createFakeUser() })}>
        <MemoryRouter>
          <Story />
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

/** 閉じた状態。トリガーだけが見える */
export const Default: Story = {}

/** 開いた状態。中にはログアウトボタンだけがある */
export const Open: Story = {
  play: async ({ canvasElement }) => {
    // PopoverはPortalでdocument.body配下に描画されるため、canvasElementではなくbody全体から取得する
    const body = within(canvasElement.ownerDocument.body)
    await userEvent.click(body.getByRole('button', { name: 'アカウント' }))
    await expect(await body.findByRole('button', { name: 'ログアウト' })).toBeInTheDocument()
  },
}
