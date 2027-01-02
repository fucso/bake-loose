import { useRef, useState } from "react"
import { useMutation } from "urql"

import type { ImageLoad } from "@/components/images/use-image-load-states"
import { Button } from "@/components/ui/button"
import { Dialog, DialogPopup, DialogTitle } from "@/components/ui/dialog"
import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import type { Image } from "@/lib/trial"

const REMOVE_IMAGE_MUTATION = `
  mutation RemoveImage($id: ID!) {
    removeImage(id: $id)
  }
`

type ImageViewerDialogProps = {
  image: Image
  label: string
  load: ImageLoad
  onClose: () => void
  onRemoved: (id: string) => void
  onChanged: () => void
}

const ImageViewerDialog = ({
  image,
  label,
  load,
  onClose,
  onRemoved,
  onChanged,
}: ImageViewerDialogProps) => {
  const [confirming, setConfirming] = useState(false)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [{ fetching: removing }, removeImage] = useMutation<
    { removeImage: string },
    { id: string }
  >(REMOVE_IMAGE_MUTATION)
  const removingRef = useRef(false)

  const handleRemove = async () => {
    if (removingRef.current) {
      return
    }
    removingRef.current = true
    setErrorMessage(null)
    const result = await removeImage({ id: image.id })
    removingRef.current = false
    if (result.error) {
      setErrorMessage(toUserFacingErrorMessage(result.error, "画像の削除に失敗しました"))
      if (result.error.graphQLErrors.length > 0) {
        onChanged()
      }
      return
    }
    onRemoved(image.id)
    onChanged()
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        // 送信中に閉じると、失敗を表示する場所が無くなる
        if (!open && !removingRef.current) {
          onClose()
        }
      }}
    >
      <DialogPopup className="flex flex-col gap-3">
        <DialogTitle>{label}</DialogTitle>

        {load.failed ? (
          <div className="flex flex-col items-center gap-2 rounded-lg bg-muted p-6 text-sm text-muted-foreground">
            <p>画像を読み込めません</p>
            <Button type="button" variant="outline" size="sm" onClick={load.retry}>
              再読み込み
            </Button>
          </div>
        ) : (
          <img
            src={image.url}
            alt={label}
            onError={load.onError}
            onLoad={load.onLoad}
            className="max-h-[60dvh] w-full object-contain"
          />
        )}

        {errorMessage && (
          <p role="alert" className="text-sm text-destructive">
            {errorMessage}
          </p>
        )}

        {confirming ? (
          <div className="flex flex-col gap-2">
            <p className="text-sm">この画像を削除しますか？</p>
            <div className="flex justify-end gap-2">
              <Button
                type="button"
                variant="outline"
                disabled={removing}
                onClick={() => setConfirming(false)}
              >
                キャンセル
              </Button>
              <Button type="button" variant="destructive" disabled={removing} onClick={handleRemove}>
                削除する
              </Button>
            </div>
          </div>
        ) : (
          <div className="flex justify-between gap-2">
            <Button type="button" variant="destructive" onClick={() => setConfirming(true)}>
              削除
            </Button>
            <Button type="button" variant="outline" onClick={onClose}>
              閉じる
            </Button>
          </div>
        )}
      </DialogPopup>
    </Dialog>
  )
}

export { ImageViewerDialog }
