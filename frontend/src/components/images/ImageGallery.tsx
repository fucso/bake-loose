import { Camera, ImagePlus, LoaderCircle } from "lucide-react"
import { useRef, useState, type ChangeEvent } from "react"

import { ImageThumbnail } from "@/components/images/ImageThumbnail"
import { ImageViewerDialog } from "@/components/images/ImageViewerDialog"
import { useImageLoadStates } from "@/components/images/use-image-load-states"
import { useImageUploads } from "@/components/images/use-image-uploads"
import { Button } from "@/components/ui/button"
import { MAX_IMAGES, type Image, type ImageTarget } from "@/lib/trial"

type ImageGalleryProps = {
  target: ImageTarget
  images: Image[]
  onChanged: () => void
  onUrlExpired: () => void
}

const ImageGallery = ({ target, images, onChanged, onUrlExpired }: ImageGalleryProps) => {
  const { entries, add, retry, dismiss } = useImageUploads({ target, images, onChanged })
  const loadOf = useImageLoadStates(onUrlExpired)
  // 削除した画像と送信済みの画像は、サーバーの一覧の取り直しを待たずに反映する
  const [removedIds, setRemovedIds] = useState<ReadonlySet<string>>(new Set())
  const [openedId, setOpenedId] = useState<string | null>(null)
  const [skippedCount, setSkippedCount] = useState(0)
  const cameraRef = useRef<HTMLInputElement>(null)
  const libraryRef = useRef<HTMLInputElement>(null)

  const listedIds = new Set(images.map((image) => image.id))
  const sentImages = entries.flatMap(({ state }) =>
    state.kind === "sent" && !listedIds.has(state.image.id) ? [state.image] : []
  )
  const shown = [...images, ...sentImages].filter((image) => !removedIds.has(image.id))
  const pending = entries.filter(
    ({ state }) => state.kind === "waiting" || state.kind === "sending"
  )
  const failures = entries.flatMap(({ localId, file, state }) =>
    state.kind === "failed" ? [{ localId, fileName: file.name, ...state }] : []
  )
  const remaining = Math.max(0, MAX_IMAGES - shown.length - pending.length)
  const openedIndex = shown.findIndex((image) => image.id === openedId)
  const opened = openedIndex === -1 ? null : shown[openedIndex]

  const handleSelect = (event: ChangeEvent<HTMLInputElement>) => {
    const files = Array.from(event.target.files ?? [])
    // 同じファイルをもう一度選んでも change が発火するようにする
    event.target.value = ""
    add(files.slice(0, remaining))
    setSkippedCount(Math.max(0, files.length - remaining))
  }

  return (
    <section
      aria-label={target.kind === "trial" ? "完成の写真" : "工程の写真"}
      data-slot="image-gallery"
      className="flex flex-col gap-2"
    >
      {shown.length + pending.length > 0 && (
        <ul className="grid grid-cols-3 gap-2">
          {shown.map((image, index) => (
            <li key={image.id}>
              <ImageThumbnail
                image={image}
                label={`画像 ${index + 1}`}
                load={loadOf(image)}
                onOpen={() => setOpenedId(image.id)}
              />
            </li>
          ))}
          {pending.map(({ localId, state }) => (
            <li
              key={localId}
              className="flex aspect-square flex-col items-center justify-center gap-1 rounded-lg border border-dashed border-border text-xs text-muted-foreground"
            >
              {state.kind === "sending" ? (
                <span role="status" className="flex flex-col items-center gap-1">
                  <LoaderCircle aria-hidden="true" className="size-5 animate-spin" />
                  送信中
                </span>
              ) : (
                <span>送信待ち</span>
              )}
            </li>
          ))}
        </ul>
      )}

      {failures.map(({ localId, fileName, reason, message }) => (
        <div
          key={localId}
          className="flex flex-col gap-1 rounded-lg border border-destructive/40 p-2 text-sm"
        >
          <p role="alert" className="break-all text-destructive">
            {fileName}: {message}
          </p>
          <div className="flex justify-end gap-2">
            {reason === "error" && remaining > 0 && (
              <Button type="button" variant="outline" size="sm" onClick={() => retry(localId)}>
                やり直す
              </Button>
            )}
            <Button type="button" variant="ghost" size="sm" onClick={() => dismiss(localId)}>
              閉じる
            </Button>
          </div>
        </div>
      ))}

      {skippedCount > 0 && (
        <p role="alert" className="text-sm text-destructive">
          画像は{MAX_IMAGES}枚までのため、{skippedCount}枚は追加しませんでした
        </p>
      )}

      {remaining > 0 && (
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => cameraRef.current?.click()}
          >
            <Camera aria-hidden="true" />
            撮影する
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => libraryRef.current?.click()}
          >
            <ImagePlus aria-hidden="true" />
            写真を選ぶ
          </Button>
          <input
            ref={cameraRef}
            type="file"
            accept="image/*"
            capture="environment"
            aria-label="撮影した画像"
            hidden
            onChange={handleSelect}
          />
          <input
            ref={libraryRef}
            type="file"
            accept="image/*"
            multiple
            aria-label="選んだ画像"
            hidden
            onChange={handleSelect}
          />
        </div>
      )}

      {opened && (
        <ImageViewerDialog
          key={opened.id}
          image={opened}
          label={`画像 ${openedIndex + 1}`}
          load={loadOf(opened)}
          onClose={() => setOpenedId(null)}
          onRemoved={(id) => {
            setRemovedIds((ids) => new Set(ids).add(id))
            setOpenedId(null)
            setSkippedCount(0)
          }}
          onChanged={onChanged}
        />
      )}
    </section>
  )
}

export { ImageGallery }
export type { ImageGalleryProps }
