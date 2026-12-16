import type { Meta, StoryObj } from '@storybook/react-vite'
import { fn, userEvent, within } from 'storybook/test'
import { Provider } from 'urql'

import { ParameterSheet } from './ParameterSheet'
import { createMockClient, MockGraphQLError, type MockQueryResponses } from '../../../test/mocks/urql'
import type { Parameter } from '@/lib/trial'

const withClient = (responses: MockQueryResponses) => (Story: () => React.ReactElement) => (
  <Provider value={createMockClient(responses)}>
    <Story />
  </Provider>
)

const quantityParameter: Parameter = {
  id: 'param-1',
  parameterType: 'KEY_VALUE',
  content: {
    type: 'key_value',
    key: '強力粉',
    value: { type: 'quantity', amount: 300, unit: 'g' },
  },
}

const durationParameter: Parameter = {
  id: 'param-2',
  parameterType: 'DURATION',
  content: { type: 'duration', duration: { value: 90, unit: 'minute' }, note: '一次発酵' },
}

const timeMarkerParameter: Parameter = {
  id: 'param-3',
  parameterType: 'TIME_MARKER',
  content: { type: 'time_marker', at: { value: 30, unit: 'minute' }, note: '焼成開始から' },
}

const textParameter: Parameter = {
  id: 'param-4',
  parameterType: 'TEXT',
  content: { type: 'text', value: '生地がべたつく場合は打ち粉を追加' },
}

const meta = {
  title: 'trials/ParameterSheet',
  component: ParameterSheet,
  parameters: {
    layout: 'fullscreen',
  },
  tags: ['autodocs'],
  args: {
    open: true,
    onOpenChange: fn(),
    trialId: 'trial-1',
    stepId: 'step-1',
    onSaved: fn(),
  },
  decorators: [withClient({})],
} satisfies Meta<typeof ParameterSheet>

export default meta

type Story = StoryObj<typeof meta>

export const Add: Story = {}

export const EditQuantity: Story = {
  args: {
    parameter: quantityParameter,
  },
}

export const EditDuration: Story = {
  args: {
    parameter: durationParameter,
  },
}

/** 時間マーカーの編集。時間量のラベルは「経過時点」になる */
export const EditTimeMarker: Story = {
  args: {
    parameter: timeMarkerParameter,
  },
}

export const EditText: Story = {
  args: {
    parameter: textParameter,
  },
}

export const ValidationError: Story = {
  play: async ({ canvasElement }) => {
    // シートは Portal で body 直下に描画されるため、body から探す
    const body = within(canvasElement.ownerDocument.body)
    await userEvent.click(await body.findByRole('button', { name: '保存' }))
  },
}

export const AddError: Story = {
  decorators: [withClient({ AddParameter: new MockGraphQLError('工程は完了済みです') })],
}
