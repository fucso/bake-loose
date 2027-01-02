import type { Meta, StoryObj } from '@storybook/react-vite'

import { ShareLinkButton } from './ShareLinkButton'

const meta = {
  title: 'trials/ShareLinkButton',
  component: ShareLinkButton,
  args: { trialId: '11111111-1111-4111-8111-111111111111' },
  decorators: [
    (Story) => (
      <div className="flex w-80 flex-wrap items-center gap-2">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof ShareLinkButton>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}
