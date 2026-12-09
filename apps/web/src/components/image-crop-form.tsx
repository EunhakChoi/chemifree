import { useId, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import type { ImageObject } from '@/editor/image'
import { IMAGE_CROP_MESSAGE, cropFromInsets, imageCropCommands, imageCropUnchanged, insetsOf, parseCropInset, type ImageCropEdit } from '@/editor/image-crop-edit'
import { useComposition } from '@/hooks/use-composition'
import type { DocumentEditor } from '@/hooks/use-document-editor'
import type { DocumentView } from '@/lib/document-contract'
import type { ImageCrop } from '@/lib/document-contract/model'

/** The inset fields in order; each names an edge of the original PNG whatever the orientation. */
const INSET_LABELS = ['Left', 'Top', 'Right', 'Bottom'] as const

/** Crop one selected image by whole-pixel insets of its stored PNG through set_image_crop (CONTRACT.md "Image crop (P36 S5a)"). The service computes the box; the PNG bytes are never changed. */
export function ImageCropForm({ document, image, editor }: { document: DocumentView; image: ImageObject; editor: DocumentEditor }) {
  const id = useId()
  const [texts, setTexts] = useState(() => {
    const stored = insetsOf(image)
    return [stored.left, stored.top, stored.right, stored.bottom].map((value) => String(value))
  })
  const { composing, handlers: composition } = useComposition()
  const parsed = texts.map((text) => parseCropInset(text))
  const [left, top, right, bottom] = parsed
  const crop = left !== null && top !== null && right !== null && bottom !== null ? cropFromInsets(image, { left, top, right, bottom }) : undefined
  const canApply = crop !== undefined && !imageCropUnchanged(image, crop)
  const locked = editor.busy || composing
  const allParsed = parsed.every((value) => value !== null)
  const fieldInvalid = (index: number) => parsed[index] === null || (allParsed && crop === undefined)
  const kept = crop === undefined ? null : crop === null ? { width: image.pixel_width, height: image.pixel_height } : crop
  const originalSize = `Original size ${image.pixel_width} × ${image.pixel_height} px`
  function submit(next: ImageCrop | null) {
    if (locked) return
    const edit: ImageCropEdit = { documentId: document.id, revision: document.revision, image, crop: next }
    void editor.apply((latest) => imageCropCommands(latest, edit))
  }
  return <form aria-label={`Crop of ${image.id}`} className="flex min-w-0 flex-col gap-2" onSubmit={(event) => {
    event.preventDefault()
    if (crop !== undefined && canApply) submit(crop)
  }}>
    <p className="text-xs">{kept === null ? `${originalSize}.` : `${originalSize}; kept size ${kept.width} × ${kept.height} px.`}</p>
    <FieldGroup>
      {texts.map((text, index) => <Field key={INSET_LABELS[index]} data-disabled={editor.busy} data-invalid={fieldInvalid(index)}>
        <FieldLabel htmlFor={`${id}-${index}`}>{INSET_LABELS[index]}</FieldLabel>
        <Input id={`${id}-${index}`} value={text} inputMode="numeric" disabled={editor.busy} aria-invalid={fieldInvalid(index)} aria-describedby={`${id}-help`}
          {...composition} onChange={(event) => {
            const value = event.target.value
            setTexts((current) => current.map((entry, at) => at === index ? value : entry))
          }} />
      </Field>)}
    </FieldGroup>
    <FieldDescription id={`${id}-help`}>Pixels of the original PNG, before rotation and mirroring.</FieldDescription>
    {crop === undefined && <FieldError role="alert">{IMAGE_CROP_MESSAGE}</FieldError>}
    <div className="flex flex-wrap gap-2">
      <Button type="submit" variant="outline" size="sm" disabled={locked || !canApply}>Apply crop</Button>
      <Button type="button" variant="outline" size="sm" disabled={locked || image.crop === null} onClick={() => submit(null)}>Remove crop</Button>
    </div>
  </form>
}
