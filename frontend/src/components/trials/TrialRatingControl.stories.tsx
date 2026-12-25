import type { Meta, StoryObj } from '@storybook/react-vite'
import { Provider } from 'urql'
import { userEvent, within } from 'storybook/test'

import { TrialRatingControl } from './TrialRatingControl'
import { createMockClient } from '../../../test/mocks/urql'

const meta = {
  title: 'trials/TrialRatingControl',
  component: TrialRatingControl,
  args: { trialId: 'trial-1', rating: null },
  decorators: [
    (Story) => (
      <Provider value={createMockClient({})}>
        <div className="w-80">
          <Story />
        </div>
      </Provider>
    ),
  ],
} satisfies Meta<typeof TrialRatingControl>

export default meta

type Story = StoryObj<typeof meta>

export const Unrated: Story = {}

export const Rated: Story = { args: { rating: 4 } }

export const RatedZero: Story = { args: { rating: 0 } }

/** 保存済みと違う星を選び、決定を押せる状態 */
export const DraftSelected: Story = {
  args: { rating: 2 },
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('radio', { name: '星4' }))
  },
}
