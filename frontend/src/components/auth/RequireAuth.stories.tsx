import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter, Route, Routes } from 'react-router-dom'

import { AuthProvider } from '@/lib/auth'
import LoginPage from '@/pages/LoginPage'
import { createFakeAuthClient } from '../../../test/mocks/auth'
import RequireAuth from './RequireAuth'

const meta = {
  title: 'auth/RequireAuth',
  component: RequireAuth,
  parameters: { layout: 'fullscreen' },
  tags: ['autodocs'],
} satisfies Meta<typeof RequireAuth>

export default meta

type Story = StoryObj<typeof meta>

const withAuth = (status: 'loading' | 'signedOut' | 'signedIn'): Story['decorators'] => [
  () => (
    <AuthProvider client={createFakeAuthClient({ status }).client}>
      <MemoryRouter initialEntries={['/projects']}>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          <Route element={<RequireAuth />}>
            <Route path="/projects" element={<p className="p-8">保護された画面</p>} />
          </Route>
        </Routes>
      </MemoryRouter>
    </AuthProvider>
  ),
]

export const Loading: Story = { decorators: withAuth('loading') }
export const SignedOut: Story = { decorators: withAuth('signedOut') }
export const SignedIn: Story = { decorators: withAuth('signedIn') }
