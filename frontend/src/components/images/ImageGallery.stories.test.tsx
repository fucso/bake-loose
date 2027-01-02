import { render } from '@testing-library/react'
import { composeStories } from '@storybook/react-vite'
import { describe, it, vi } from 'vitest'

import * as stories from './ImageGallery.stories'

// jsdom には画像の読み込みと canvas の描画が無いため、形式だけで判定する
vi.mock('@/lib/image-resize', async (importOriginal) => {
  const original = await importOriginal<typeof import('@/lib/image-resize')>()
  return {
    ...original,
    resizeToJpeg: async (file: File) => {
      if (file.type === 'image/heic') {
        throw new original.UnsupportedImageError()
      }
      return file
    },
  }
})

// play が、story の見せたい状態に到達することを確かめる
describe('ImageGallery stories', () => {
  it.each(Object.entries(composeStories(stories)))('%s', async (_name, Story) => {
    const { container } = render(<Story />)
    await Story.play?.({ canvasElement: container })
  })
})
