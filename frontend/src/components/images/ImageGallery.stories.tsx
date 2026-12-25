import type { Meta, StoryObj } from '@storybook/react-vite'
import { useState, type ComponentProps, type ReactElement } from 'react'
import { expect, fireEvent, fn, waitFor, within } from 'storybook/test'
import { Client, Provider, type Exchange } from 'urql'
import { mergeMap, never, pipe } from 'wonka'

import { ImageGallery } from './ImageGallery'
import { createMockClient, MockGraphQLError } from '../../../test/mocks/urql'

const picture = (color: string) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"><rect width="400" height="300" fill="${color}"/></svg>`,
  )}`

const images = (count: number) =>
  Array.from({ length: count }, (_, i) => ({
    id: `image-${i + 1}`,
    url: picture(['#d97706', '#92400e', '#fbbf24'][i % 3]),
  }))

// ブラウザでは実際に縮小するため、読み込める画像を渡す（1x1 の PNG）
const PNG =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='

const selectFile = (canvasElement: HTMLElement, file: File) =>
  fireEvent.change(within(canvasElement).getByLabelText('選んだ画像'), {
    target: { files: [file] },
  })

const photo = () =>
  new File([Uint8Array.from(atob(PNG), (c) => c.charCodeAt(0))], 'photo.png', { type: 'image/png' })

// 応答を返さない
const pendingExchange: Exchange = () => (ops$) =>
  pipe(
    ops$,
    mergeMap(() => never),
  )

const pendingClient = new Client({ url: 'http://mock.test/graphql', exchanges: [pendingExchange] })

// story の decorator は meta の decorator より内側に適用されるため、story ごとの指定が優先される
const withClient = (client: Client) => (Story: () => ReactElement) => (
  <Provider value={client}>
    <Story />
  </Provider>
)

const meta = {
  title: 'images/ImageGallery',
  component: ImageGallery,
  parameters: {
    layout: 'padded',
  },
  tags: ['autodocs'],
  args: {
    target: { kind: 'trial', trialId: 'trial-1' },
    images: [],
    onChanged: fn(),
    onUrlExpired: fn(),
  },
  decorators: [withClient(createMockClient({}))],
} satisfies Meta<typeof ImageGallery>

export default meta

type Story = StoryObj<typeof meta>

export const Empty: Story = {}

export const WithImages: Story = {
  args: { images: images(4) },
}

/** 上限の 10 枚。追加の操作は表示しない */
export const Full: Story = {
  args: { images: images(10) },
}

export const Sending: Story = {
  decorators: [withClient(pendingClient)],
  play: async ({ canvasElement }) => {
    selectFile(canvasElement, photo())
    await waitFor(() => expect(within(canvasElement).getByText('送信中')).toBeVisible())
  },
}

export const Failed: Story = {
  args: { images: images(2) },
  decorators: [
    withClient(createMockClient({ AddTrialImage: new MockGraphQLError('画像の保存に失敗しました') })),
  ],
  play: async ({ canvasElement }) => {
    selectFile(canvasElement, photo())
    await waitFor(() =>
      expect(within(canvasElement).getByRole('button', { name: 'やり直す' })).toBeVisible(),
    )
  },
}

export const Unsupported: Story = {
  play: async ({ canvasElement }) => {
    selectFile(canvasElement, new File(['not an image'], 'photo.heic', { type: 'image/heic' }))
    await waitFor(() =>
      expect(within(canvasElement).getByRole('alert')).toHaveTextContent('使えない形式の画像です'),
    )
  },
}

// URL を取り直すたびに、別の壊れた URL を返す親
const WithBrokenUrls = (props: ComponentProps<typeof ImageGallery>) => {
  const [version, setVersion] = useState(0)
  return (
    <ImageGallery
      {...props}
      images={[{ id: 'image-1', url: `data:image/jpeg;base64,broken${version}` }]}
      onUrlExpired={() => setVersion((current) => current + 1)}
    />
  )
}

/** 期限切れの URL を取り直しても読み込めない状態 */
export const ExpiredUrl: Story = {
  render: (args) => <WithBrokenUrls {...args} />,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    // ブラウザは自分で error を発火するが、jsdom は発火しないため、ここでも発火させる
    await waitFor(() => {
      const img = canvas.queryByRole('img')
      if (img) {
        fireEvent.error(img)
      }
      expect(canvas.getByText('画像を読み込めません')).toBeVisible()
    })
  },
}
