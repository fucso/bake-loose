import type { Meta, StoryObj } from '@storybook/react-vite'
import { userEvent, within } from 'storybook/test'
import { MemoryRouter } from 'react-router-dom'

import { FakeAuthProvider } from '../../../test/mocks/auth'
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
      <FakeAuthProvider initialStatus="signedIn">
        <MemoryRouter>
          <Story />
        </MemoryRouter>
      </FakeAuthProvider>
    ),
  ],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}

/** メニューを開くと「ログアウト」だけが表示される */
export const Open: Story = {
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'アカウント' }))
  },
}
