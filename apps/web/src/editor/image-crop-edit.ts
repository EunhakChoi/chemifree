import type { ImageObject } from '@/editor/image'
import type { Command, DocumentView } from '@/lib/document-contract'
import { imageCropFits, isImageCrop, type ImageCrop } from '@/lib/document-contract/model'

/** Pixels removed from each edge of the stored PNG before orientation (CONTRACT.md "Image crop (P36 S5a)"): the crop form's Left, Top, Right and Bottom. */
export interface CropInsets {
  left: number
  top: number
  right: number
  bottom: number
}

/** The crop form's message for any invalid inset or a crop that keeps no pixel in a direction. */
export const IMAGE_CROP_MESSAGE = 'Enter whole pixels; at least 1 px must remain in each direction.'

/** A whole number of pixels written in ASCII digits; surrounding spaces are ignored. Blank, signs, decimals, exponents and hex are null, never 0. */
export function parseCropInset(text: string): number | null {
  const trimmed = text.trim()
  if (!/^\d+$/.test(trimmed)) return null
  const value = Number(trimmed)
  return Number.isSafeInteger(value) ? value : null
}

/** The insets of the stored crop: left = x, top = y, right = pixel_width - x - width, bottom = pixel_height - y - height; all 0 when crop is null. Orientation plays no part. */
export function insetsOf(image: Pick<ImageObject, 'crop' | 'pixel_width' | 'pixel_height'>): CropInsets {
  const crop = image.crop
  if (crop === null) return { left: 0, top: 0, right: 0, bottom: 0 }
  return { left: crop.x, top: crop.y, right: image.pixel_width - crop.x - crop.width, bottom: image.pixel_height - crop.y - crop.height }
}

/** The crop that `insets` keep: {x: left, y: top, width: W - left - right, height: H - top - bottom}; null when all four are 0 (the whole PNG); undefined when an inset is not a non-negative whole number or less than 1 px would remain in a direction. */
export function cropFromInsets(image: Pick<ImageObject, 'pixel_width' | 'pixel_height'>, insets: CropInsets): ImageCrop | null | undefined {
  const { left, top, right, bottom } = insets
  if (![left, top, right, bottom].every((inset) => Number.isSafeInteger(inset) && inset >= 0)) return undefined
  const width = image.pixel_width - left - right
  const height = image.pixel_height - top - bottom
  if (width < 1 || height < 1) return undefined
  if (left === 0 && top === 0 && right === 0 && bottom === 0) return null
  return { x: left, y: top, width, height }
}

/** Whether `crop` is the stored canonical crop, compared field by field: setting it again would be a no-op. */
export function imageCropUnchanged(image: Pick<ImageObject, 'crop'>, crop: ImageCrop | null): boolean {
  const stored = image.crop
  if (stored === null || crop === null) return stored === crop
  return stored.x === crop.x && stored.y === crop.y && stored.width === crop.width && stored.height === crop.height
}

/** A crop edit captured at the press. */
export interface ImageCropEdit {
  documentId: string
  revision: number
  /** The image as it was at the press. */
  image: ImageObject
  crop: ImageCrop | null
}

/** Preserve the press-time document, revision and image; only a valid changed crop is sent, as one set_image_crop. The service computes the box. */
export function imageCropCommands(document: DocumentView, edit: ImageCropEdit): Command[] | null {
  if (document.id !== edit.documentId || document.revision !== edit.revision) return null
  if (edit.crop !== null && !(isImageCrop(edit.crop) && imageCropFits(edit.crop, edit.image.pixel_width, edit.image.pixel_height))) return null
  const current = document.scene?.objects?.find((object) => object.id === edit.image.id)
  if (current?.kind !== 'image' || JSON.stringify(current) !== JSON.stringify(edit.image)) return null
  if (imageCropUnchanged(edit.image, edit.crop)) return null
  return [{ op: 'set_image_crop', object: edit.image.id, crop: edit.crop === null ? null : { ...edit.crop } }]
}
