import { describe, expect, it, vi } from 'vitest'

import { fitWithin, resizeToJpeg, UnsupportedImageError } from './image-resize'

describe('fitWithin', () => {
  it.each([
    ['横長', 4032, 3024, { width: 2048, height: 1536 }],
    ['縦長', 3024, 4032, { width: 1536, height: 2048 }],
    ['上限ちょうど', 2048, 1000, { width: 2048, height: 1000 }],
    ['小さい画像は拡大しない', 640, 480, { width: 640, height: 480 }],
    ['極端に細長い画像も 1px は残す', 10000, 1, { width: 2048, height: 1 }],
  ])('%s', (_name, width, height, expected) => {
    expect(fitWithin(width, height, 2048)).toEqual(expected)
  })
})

describe('resizeToJpeg', () => {
  it('読み込めないファイルは UnsupportedImageError にする', async () => {
    vi.stubGlobal('createImageBitmap', () => Promise.reject(new DOMException('decode')))

    await expect(resizeToJpeg(new File(['x'], 'a.heic'))).rejects.toBeInstanceOf(
      UnsupportedImageError,
    )
  })
})
