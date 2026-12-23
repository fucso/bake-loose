import type { Meta, StoryObj } from '@storybook/react-vite'
import { Provider } from 'urql'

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

/** 未レビュー。どの星も選択されていない */
export const Unrated: Story = {}

export const Rated: Story = { args: { rating: 4 } }

/** 星0も選べる */
export const RatedZero: Story = { args: { rating: 0 } }
