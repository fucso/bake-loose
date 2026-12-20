import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter, Route, Routes } from 'react-router-dom'

import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthContext } from '@/lib/auth'
import RootLayout from './RootLayout'

const meta = {
  title: 'layouts/RootLayout',
  component: RootLayout,
  parameters: {
    layout: 'fullscreen',
  },
  tags: ['autodocs'],
  decorators: [
    () => (
      <AuthContext value={createFakeAuthClient({ status: 'signedIn', uid: 'user-1' })}>
        <MemoryRouter>
          <Routes>
            <Route path="/" element={<RootLayout />}>
              <Route index element={<p>ページの内容</p>} />
            </Route>
          </Routes>
        </MemoryRouter>
      </AuthContext>
    ),
  ],
} satisfies Meta<typeof RootLayout>

export default meta

type Story = StoryObj<typeof meta>

/** ヘッダーの右端にアカウントメニューを置く */
export const Default: Story = {}
