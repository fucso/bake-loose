import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { Provider } from 'urql'
import { userEvent, within } from 'storybook/test'

import { AuthContext } from '@/auth/auth-context'
import SharedTrialPage from './SharedTrialPage'
import { createMockClient, MockGraphQLError, type MockQueryResponses } from '../../test/mocks/urql'

const TRIAL_ID = '11111111-1111-4111-8111-111111111111'

const sharedTrial = (overrides: Record<string, unknown> = {}) => ({
  sharedTrial: {
    id: TRIAL_ID,
    name: '加水率70%',
    completedAt: '2026-01-01T12:00:00+09:00',
    myRating: null,
    canReview: true,
    ...overrides,
  },
})

const withPage =
  (responses: MockQueryResponses, uid: string | null = null) =>
  (Story: () => React.ReactElement) => (
    <AuthContext.Provider value={{ loading: false, uid, signedOutByUser: false, signIn: async () => {}, signOut: async () => {} }}>
      <Provider value={createMockClient(responses)}>
        <MemoryRouter initialEntries={[`/shared/${TRIAL_ID}`]}>
          <Routes>
            <Route path="/shared/:trialId" element={<Story />} />
          </Routes>
        </MemoryRouter>
      </Provider>
    </AuthContext.Provider>
  )

const meta = {
  title: 'pages/SharedTrialPage',
  component: SharedTrialPage,
  parameters: { layout: 'fullscreen' },
  tags: ['autodocs'],
} satisfies Meta<typeof SharedTrialPage>

export default meta

type Story = StoryObj<typeof meta>

/** 未ログインで、まだ星をつけていない */
export const Unreviewed: Story = {
  decorators: [withPage({ SharedTrial: sharedTrial() })],
}

/** 未ログインで、星をつけ済み。つけた星が選択状態になる */
export const Reviewed: Story = {
  decorators: [withPage({ SharedTrial: sharedTrial({ myRating: 4 }) })],
}

/** ログイン中にレビューしたブラウザを、いまは未ログインで開いた。変更にはログインが必要 */
export const ReviewedLoginRequired: Story = {
  decorators: [withPage({ SharedTrial: sharedTrial({ canReview: false, myRating: 4 }) })],
}

/** ログイン中は、ログインの導線を出さずアプリへの導線を出す */
export const SignedIn: Story = {
  decorators: [withPage({ SharedTrial: sharedTrial({ myRating: 3 }) }, 'u1')],
}

/** 存在しない Trial と完成していない Trial は同じ表示になる */
export const NotFound: Story = {
  decorators: [withPage({ SharedTrial: new MockGraphQLError('指定された Trial が見つかりません', 'NOT_FOUND') })],
}

/** 星の送信に失敗した。エラーを表示し、星は送信前のまま */
export const RateFailed: Story = {
  decorators: [
    withPage({
      SharedTrial: sharedTrial({ myRating: 2 }),
      RateSharedTrial: new MockGraphQLError('星の送信に失敗しました'),
    }),
  ],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await userEvent.click(await canvas.findByRole('radio', { name: '星5' }))
    await userEvent.click(canvas.getByRole('button', { name: '決定' }))
  },
}
