import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { FakeAuthProvider } from '../../test/mocks/auth'
import LoginPage from './LoginPage'

const meta = {
  title: 'pages/LoginPage',
  component: LoginPage,
  parameters: {
    layout: 'fullscreen',
  },
  tags: ['autodocs'],
  decorators: [
    (Story) => (
      <FakeAuthProvider initialStatus="signedOut">
        <MemoryRouter initialEntries={['/login']}>
          <Story />
        </MemoryRouter>
      </FakeAuthProvider>
    ),
  ],
} satisfies Meta<typeof LoginPage>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}

/** 認証状態の確認中はボタンの代わりにスピナーを表示する */
export const Loading: Story = {
  decorators: [
    (Story) => (
      <FakeAuthProvider initialStatus="loading">
        <MemoryRouter initialEntries={['/login']}>
          <Story />
        </MemoryRouter>
      </FakeAuthProvider>
    ),
  ],
}
