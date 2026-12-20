import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'
import { StaticAuthProvider } from '@/lib/auth'
import LoginPage from './LoginPage'

const meta = {
  title: 'pages/LoginPage',
  component: LoginPage,
  parameters: { layout: 'fullscreen' },
  decorators: [
    (Story) => (
      <StaticAuthProvider
        value={{ state: 'signedOut', signIn: async () => {}, signOut: async () => {} }}
      >
        <MemoryRouter>
          <Story />
        </MemoryRouter>
      </StaticAuthProvider>
    ),
  ],
  tags: ['autodocs'],
} satisfies Meta<typeof LoginPage>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}
