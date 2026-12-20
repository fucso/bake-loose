import type { Meta, StoryObj } from '@storybook/react-vite'

import { Input } from './input'

const meta = {
  title: 'ui/Input',
  component: Input,
  parameters: {
    layout: 'padded',
  },
  tags: ['autodocs'],
  args: {
    placeholder: '入力してください',
  },
} satisfies Meta<typeof Input>

export default meta

type Story = StoryObj<typeof meta>

export const Default: Story = {}

export const Filled: Story = {
  args: {
    defaultValue: '強力粉',
  },
}

export const Disabled: Story = {
  args: {
    defaultValue: '強力粉',
    disabled: true,
  },
}

// モバイルで数字キーパッドが出るよう inputMode を指定する
export const Decimal: Story = {
  args: {
    inputMode: 'decimal',
    defaultValue: '300',
  },
}
