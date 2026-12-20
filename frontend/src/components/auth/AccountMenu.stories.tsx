import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient } from '../../../test/mocks/auth'
import AccountMenu from './AccountMenu'

const meta = {
  title: 'auth/AccountMenu',
  component: AccountMenu,
  parameters: { layout: 'centered' },
  tags: ['autodocs'],
  decorators: [
    (Story) => (
      <AuthProvider client={createFakeAuthClient({ status: 'signedIn' }).client}>
        <MemoryRouter>
          <div className="flex w-64 justify-end">
            <Story />
          </div>
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}
