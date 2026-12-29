/** A design before it is made: what it says and how it looks, and the command that makes it a page. */
import type { Size } from '../design/model'
import type { Step } from '../openDesign'
import type { Kind } from './kinds'
import type { Look, Paint } from './looks'
import type { Words } from './words'

/** The file of a picture, as `page.compose` and `image.add` take it. */
export type Picture = Readonly<Record<string, unknown>>
export type Brand = Readonly<Record<Paint, string>>

/** Words, a look and an arrangement, each of which can be changed alone. */
export type Plan = {
  kind: Kind
  arrangement: string
  look: Look
  /** The brand colors of the design where they stay as they are: the look gives its letters alone. */
  keeps?: Brand
  words: Words
  mark?: string
  size?: Size
  picture?: Picture
}

/** What makes `plan` the page `page`, in place of all that is on it. */
export const composing = ({ arrangement, look, keeps, words, mark, picture }: Plan, page: string, language: 'en' | 'zh'): Step => ({
  command: 'page.compose',
  params: { id: page, arrangement, look: look.id, ...(look.own ? { colors: look.colors } : {}), words, ...(mark ? { mark } : {}), recolor: !keeps, language, ...picture },
})
