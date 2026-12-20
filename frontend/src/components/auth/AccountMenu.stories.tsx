import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { createFakeAuthClient } from '../../../test/mocks/auth'
import { AuthContext } from '@/lib/auth'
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
      <AuthContext value={createFakeAuthClient({ status: 'signedIn', uid: 'user-1' })}>
        <MemoryRouter>
          <Story />
        </MemoryRouter>
      </AuthContext>
    ),
  ],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

/** 折りたたまれた状態。押すとログアウトだけのメニューが開く */
export const Default: Story = {}
