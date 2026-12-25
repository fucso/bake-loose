import type { ImageLoad } from "@/components/images/use-image-load-states"
import { Button } from "@/components/ui/button"
import type { Image } from "@/lib/trial"

type ImageThumbnailProps = {
  image: Image
  label: string
  load: ImageLoad
  onOpen: () => void
}

const ImageThumbnail = ({ image, label, load, onOpen }: ImageThumbnailProps) => {
  if (load.failed) {
    return (
      <div className="flex aspect-square flex-col items-center justify-center gap-1 rounded-lg border border-border bg-muted p-1 text-center">
        {/* 読み込めない画像も削除できるよう、拡大表示は開けるようにする */}
        <button type="button" aria-label={label} onClick={onOpen} className="text-xs text-muted-foreground">
          画像を読み込めません
        </button>
        <Button type="button" variant="outline" size="xs" onClick={load.retry}>
          再読み込み
        </Button>
      </div>
    )
  }

  return (
    <button
      type="button"
      onClick={onOpen}
      className="block aspect-square w-full overflow-hidden rounded-lg border border-border bg-muted outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
    >
      <img
        src={image.url}
        alt={label}
        // 畳んだ工程カードの画像は、開くまで取得しない
        loading="lazy"
        onError={load.onError}
        onLoad={load.onLoad}
        className="size-full object-cover"
      />
    </button>
  )
}

export { ImageThumbnail }
