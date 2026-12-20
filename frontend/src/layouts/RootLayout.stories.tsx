import type { Meta, StoryObj } from '@storybook/react-vite'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'

import { AuthProvider } from '@/components/auth/AuthProvider'
import { createFakeAuthService } from '../../test/mocks/auth'
import RootLayout from './RootLayout'

const meta = {
  title: 'layouts/RootLayout',
  component: RootLayout,
  parameters: {
    layout: 'fullscreen',
  },
  tags: ['autodocs'],
  decorators: [
    () => {
      const router = createMemoryRouter(
        [{ path: '/', element: <RootLayout />, children: [{ index: true, element: <p>本文</p> }] }],
        { initialEntries: ['/'] },
      )
      return (
        <AuthProvider service={createFakeAuthService({ user: { uid: 'u1' } })}>
          <RouterProvider router={router} />
        </AuthProvider>
      )
    },
  ],
} satisfies Meta<typeof RootLayout>

export default meta

type Story = StoryObj<typeof meta>

/** ロゴのリンクと、右端のアカウントメニュー */
export const Default: Story = {}
