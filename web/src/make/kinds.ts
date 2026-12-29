/** What can be made here, and the ways each is arranged: the engine's own lists. */
import arrangements from '../../../crates/engine/model/data/arrangements.json'
import kinds from '../../../crates/engine/model/data/kinds.json'
import type { Size } from '../design/model'
import type { Words } from './words'

export const KINDS = ['poster', 'logo', 'post', 'cover', 'invitation', 'card'] as const
export type Kind = (typeof KINDS)[number]

export const KIND_SIZES = Object.fromEntries(kinds.map(({ id, width, height }) => [id, { width, height }])) as Readonly<Record<Kind, Size>>

export type Arrangement = {
  id: string
  name: { en: string; zh: string }
  kinds: readonly Kind[]
  /** What it is good for, as an agent is told. */
  about: string
  /** What it cannot do without. */
  needs?: 'picture' | 'figure' | 'details' | 'sentence'
  /** Whether it shows a picture when there is one. */
  pictured?: boolean
  /** Whether it shows a mark. */
  marked?: boolean
  /** How many facts it has room for on a page of the usual size of each kind. */
  details?: Partial<Record<Kind, number>>
}

export const ARRANGEMENTS = arrangements as readonly Arrangement[]

export const arrangementOf = (id: unknown): Arrangement | undefined => ARRANGEMENTS.find((one) => one.id === id)

/** Whether an arrangement says all of these words: a number and who it is from take the room of a fact where they have no place. */
function isRoomy({ id, details }: Arrangement, kind: Kind, words: Words): boolean {
  const most = details?.[kind]
  if (most === undefined) return true
  const facts = words.details?.length ?? 0
  if (kind === 'card') return facts <= most
  const { figure, kicker, brand } = words
  const number = figure && id !== 'figure' && ![words.title, kicker, words.subtitle, words.action, brand, ...(words.details ?? [])].some((text) => text?.includes(figure))
  if (id === 'list') return facts <= most && !number
  return facts + (number ? 1 : 0) + (kicker && brand ? 1 : 0) <= most
}

/** Those that can arrange these words; with a picture, those that show it. Those that would leave words out, only when all do. */
export function arrangementsFor(kind: Kind, words: Words, picture: boolean): readonly Arrangement[] {
  const able = arrangementsAble(kind, words, picture)
  const roomy = able.filter((one) => isRoomy(one, kind, words))
  return roomy.length ? roomy : able
}

const arrangementsAble = (kind: Kind, words: Words, picture: boolean): readonly Arrangement[] =>
  ARRANGEMENTS.filter(({ kinds: its, needs, pictured }) => its.includes(kind) && (picture ? pictured : needs !== 'picture') && (needs !== 'figure' || words.figure) && (needs !== 'details' || (words.details?.length ?? 0) > 2) && (needs !== 'sentence' || !(words.details?.length || words.action || words.figure || (words.subtitle && words.brand))))

/** What a page of this size most likely is. */
export function kindOf({ width, height }: Size): Kind {
  const share = width / height
  if (width === KIND_SIZES.logo.width && height === KIND_SIZES.logo.height) return 'logo'
  if (share > 1.6 && share < 1.85 && width < 1200) return 'card'
  if (share > 1.25) return 'cover'
  return share < 0.9 ? 'poster' : 'post'
}
