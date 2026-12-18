import type { Meta, StoryObj } from '@storybook/react-vite'
import { fn } from 'storybook/test'

import { AccountMenu } from './AccountMenu'

const meta = {
  title: 'components/AccountMenu',
  component: AccountMenu,
  parameters: { layout: 'centered' },
  tags: ['autodocs'],
  args: { onSignOut: fn() },
} satisfies Meta<typeof AccountMenu>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}
