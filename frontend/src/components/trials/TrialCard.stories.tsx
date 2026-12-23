import type { Meta, StoryObj } from '@storybook/react-vite'
import { MemoryRouter } from 'react-router-dom'

import { TrialCard } from './TrialCard'

const meta = {
  title: 'trials/TrialCard',
  component: TrialCard,
  parameters: {
    layout: 'centered',
  },
  tags: ['autodocs'],
  args: {
    projectId: 'project-1',
    trial: {
      id: 'trial-1',
      name: '加水率70%',
      status: 'IN_PROGRESS',
      completedAt: null,
    },
  },
  decorators: [
    (Story) => (
      <MemoryRouter>
        <div className="w-80">
          <Story />
        </div>
      </MemoryRouter>
    ),
  ],
} satisfies Meta<typeof TrialCard>

export default meta

type Story = StoryObj<typeof meta>

export const InProgress: Story = {}

/** 完了済みの Trial は完了バッジと完了日時を表示する */
export const Completed: Story = {
  args: {
    trial: {
      id: 'trial-2',
      name: '加水率65% / 低温長時間発酵',
      status: 'COMPLETED',
      completedAt: '2026-03-01T09:30:00+09:00',
    },
  },
}

export const Unnamed: Story = {
  args: {
    trial: {
      id: 'trial-3',
      name: null,
      status: 'IN_PROGRESS',
      completedAt: null,
    },
  },
}

const completedTrial = {
  id: 'trial-4',
  name: '加水率65% / 低温長時間発酵',
  status: 'COMPLETED',
  completedAt: '2026-03-01T09:30:00+09:00',
} as const

/** 自分も他の人もレビューしている */
export const CompletedWithReviews: Story = {
  args: {
    trial: { ...completedTrial, myRating: 5, otherReviewCount: 4, weightedAverageRating: 3.6666 },
  },
}

/** 自分の星0は、未レビューとは別に「自分 ★0」と表示する */
export const CompletedMyRatingZero: Story = {
  args: {
    trial: { ...completedTrial, myRating: 0, otherReviewCount: 0, weightedAverageRating: 0 },
  },
}

/** 他の人のレビューだけがあり、自分は未レビュー */
export const CompletedOthersOnly: Story = {
  args: {
    trial: { ...completedTrial, myRating: null, otherReviewCount: 2, weightedAverageRating: 4 },
  },
}

/** レビューが1件もない */
export const CompletedNoReviews: Story = {
  args: {
    trial: { ...completedTrial, myRating: null, otherReviewCount: 0, weightedAverageRating: null },
  },
}

/** 完成していない Trial には、レビューがあっても表示しない */
export const InProgressHidesReview: Story = {
  args: {
    trial: {
      id: 'trial-5',
      name: '記録中の試行',
      status: 'IN_PROGRESS',
      completedAt: null,
      myRating: 5,
      otherReviewCount: 4,
      weightedAverageRating: 3.6666,
    },
  },
}
