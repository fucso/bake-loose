import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createMockAuth } from '../../test/mocks/auth'
import RootLayout from './RootLayout'

const meta = {
  title: 'layouts/RootLayout',
  component: RootLayout,
  parameters: {
    layout: 'fullscreen',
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
} satisfies Meta<typeof RootLayout>

export default meta

type Story = StoryObj<typeof meta>

/** ヘッダーにロゴとアカウントメニューが表示される */
export const Default: Story = {}
