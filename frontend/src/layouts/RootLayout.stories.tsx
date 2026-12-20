import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter, Route, Routes } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import { createFakeAuthClient, createFakeUser } from '../../test/mocks/auth'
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
      <AuthProvider client={createFakeAuthClient({ initialUser: createFakeUser() })}>
        <MemoryRouter>
          <Routes>
            <Route element={<Story />}>
              <Route index element={<p>ページの内容</p>} />
            </Route>
          </Routes>
        </MemoryRouter>
      </AuthProvider>
    ),
  ],
} satisfies Meta<typeof RootLayout>

export default meta

type Story = StoryObj<typeof meta>

/** ヘッダーの左にロゴ、右にアカウントメニューが並ぶ */
export const Default: Story = {}
