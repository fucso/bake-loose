// backend が受け付ける長辺の上限
const MAX_IMAGE_EDGE = 2048
const JPEG_QUALITY = 0.85

class UnsupportedImageError extends Error {
  constructor() {
    super("使えない形式の画像です")
    this.name = "UnsupportedImageError"
  }
}

const fitWithin = (width: number, height: number, maxEdge: number) => {
  const scale = Math.min(1, maxEdge / Math.max(width, height))
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  }
}

const decode = async (file: File): Promise<ImageBitmap> => {
  try {
    return await createImageBitmap(file, { imageOrientation: "from-image" })
  } catch {
    throw new UnsupportedImageError()
  }
}

// canvas で描き直して書き出すと EXIF（撮影位置を含む）が残らない
const resizeToJpeg = async (file: File): Promise<File> => {
  const bitmap = await decode(file)
  const canvas = document.createElement("canvas")
  try {
    const { width, height } = fitWithin(bitmap.width, bitmap.height, MAX_IMAGE_EDGE)
    canvas.width = width
    canvas.height = height
    const context = canvas.getContext("2d")
    if (!context) {
      throw new Error("canvas の 2d コンテキストを取得できません")
    }
    // JPEG は透過を持てず、透過部分が黒になるため白で塗ってから描く
    context.fillStyle = "#fff"
    context.fillRect(0, 0, width, height)
    context.imageSmoothingQuality = "high"
    context.drawImage(bitmap, 0, 0, width, height)
  } finally {
    bitmap.close()
  }

  const blob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/jpeg", JPEG_QUALITY)
  )
  if (!blob) {
    throw new Error("JPEG に変換できません")
  }
  return new File([blob], "image.jpg", { type: "image/jpeg" })
}

export { fitWithin, MAX_IMAGE_EDGE, resizeToJpeg, UnsupportedImageError }
