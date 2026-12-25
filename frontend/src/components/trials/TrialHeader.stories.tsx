import type { Meta, StoryObj } from '@storybook/react-vite'
import { fn } from 'storybook/test'
import { Provider } from 'urql'

import { TrialHeader } from './TrialHeader'
import { createMockClient, MockGraphQLError, type MockQueryResponses } from '../../../test/mocks/urql'
import type { Trial } from '@/lib/trial'

const step: Trial['steps'][number] = {
  id: 'step-1',
  name: 'こね',
  position: 0,
  startedAt: '2026-01-01T09:00:00+09:00',
  completedAt: '2026-01-01T09:30:00+09:00',
  isCompleted: true,
  images: [],
  parameters: [],
}

const trial: Trial = {
  id: 'trial-1',
  projectId: 'project-1',
  name: '加水率70%',
  memo: '室温24度・冷蔵庫で一次発酵',
  status: 'IN_PROGRESS',
  completedAt: null,
  images: [],
  steps: [step],
}

const withClient = (responses: MockQueryResponses) => (Story: () => React.ReactElement) => (
  <Provider value={createMockClient(responses)}>
    <Story />
  </Provider>
)

const meta = {
  title: 'trials/TrialHeader',
  component: TrialHeader,
  parameters: {
    layout: 'padded',
  },
  tags: ['autodocs'],
  args: {
    trial,
    onChanged: fn(),
  },
  decorators: [withClient({})],
} satisfies Meta<typeof TrialHeader>

export default meta

type Story = StoryObj<typeof meta>

export const InProgress: Story = {}

/** 工程が0件の記録中のTrial。「完了にする」は出さない */
export const NoSteps: Story = {
  args: { trial: { ...trial, steps: [] } },
}

/** 未完了の工程がある記録中のTrial。「完了にする」は出さない */
export const IncompleteStep: Story = {
  args: {
    trial: {
      ...trial,
      steps: [step, { ...step, id: 'step-2', position: 1, completedAt: null, isCompleted: false }],
    },
  },
}

export const WithoutName: Story = {
  args: {
    trial: { ...trial, name: null, memo: null },
  },
}

/** 完了済みのTrial。完了日時を表示し完了操作は出さない */
export const Completed: Story = {
  args: {
    trial: { ...trial, status: 'COMPLETED', completedAt: '2026-01-01T12:00:00+09:00' },
  },
}

/** 更新に失敗した場合。「編集」から保存するとエラーメッセージが出る */
export const UpdateError: Story = {
  decorators: [withClient({ UpdateTrial: new MockGraphQLError('試行名が長すぎます') })],
}
