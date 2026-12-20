import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter, Route, Routes } from 'react-router-dom'

import { FakeAuthProvider } from '../../test/mocks/auth'
import RootLayout from './RootLayout'

const meta = {
  title: 'layouts/RootLayout',
  component: RootLayout,
  parameters: {
    layout: 'fullscreen',
  },
  decorators: [
    (Story) => (
      <FakeAuthProvider initialStatus="signedIn">
        <MemoryRouter>
          <Routes>
            <Route element={<Story />}>
              <Route index element={<p>ページの内容</p>} />
            </Route>
          </Routes>
        </MemoryRouter>
      </FakeAuthProvider>
    ),
  ],
} satisfies Meta<typeof RootLayout>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}
