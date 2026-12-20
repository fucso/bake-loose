import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'
import { StaticAuthProvider } from '@/lib/auth'
import AccountMenu from './AccountMenu'

const meta = {
  title: 'auth/AccountMenu',
  component: AccountMenu,
  decorators: [
    (Story) => (
      <StaticAuthProvider
        value={{ state: 'signedIn', signIn: async () => {}, signOut: async () => {} }}
      >
        <MemoryRouter>
          <div className="flex justify-end p-4">
            <Story />
          </div>
        </MemoryRouter>
      </StaticAuthProvider>
    ),
  ],
  tags: ['autodocs'],
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}
