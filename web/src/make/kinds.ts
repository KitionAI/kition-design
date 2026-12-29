/** What can be made here, and the ways each is arranged. */
import type { Size } from '../design/model'
import type { Board } from './board'
import { cardCenter, cardPattern, cardPlain } from './arrangements/cards'
import { LOGO_FORMS } from './arrangements/logos'
import * as pages from './arrangements/pages'
import { markOf, MARKS } from './marks'
import type { Words } from './words'

export const KINDS = ['poster', 'logo', 'post', 'cover', 'invitation', 'card'] as const
export type Kind = (typeof KINDS)[number]

export const KIND_SIZES: Readonly<Record<Kind, Size>> = {
  poster: { width: 1080, height: 1440 },
  logo: { width: 1000, height: 1000 },
  post: { width: 1080, height: 1080 },
  cover: { width: 1200, height: 630 },
  invitation: { width: 1080, height: 1440 },
  card: { width: 1050, height: 600 },
}

export type Arrangement = {
  id: string
  name: { en: string; zh: string }
  kinds: readonly Kind[]
  /** What it is good for, as a model is told. */
  about: string
  /** What it cannot do without. */
  needs?: 'picture' | 'figure' | 'details' | 'sentence'
  /** Whether it shows a picture when there is one. */
  pictured?: boolean
  /** Whether it shows a mark. */
  marked?: boolean
  draw: (board: Board, mark?: string) => void
}

const PAGES: readonly Kind[] = ['poster', 'post', 'cover']

export const ARRANGEMENTS: readonly Arrangement[] = [
  { id: 'sunrise', name: { en: 'Sun', zh: '大圆' }, kinds: PAGES, about: 'warm and open; events, markets, openings', pictured: true, draw: pages.sunrise },
  { id: 'bands', name: { en: 'Bands', zh: '三段' }, kinds: PAGES, about: 'title, geometric pattern, facts; shops, exhibitions, openings', pictured: true, draw: pages.bands },
  { id: 'loud', name: { en: 'Loud', zh: '大字' }, kinds: PAGES, about: 'huge title on one color; a statement, short titles, announcements', draw: pages.loud },
  { id: 'label', name: { en: 'Label', zh: '标签' }, kinds: PAGES, about: 'first line of the title in a colored label; product news, tips, technology', draw: pages.label },
  { id: 'figure', name: { en: 'Number', zh: '数字' }, kinds: PAGES, about: 'one number or price in a burst; sales, discounts, countdowns', needs: 'figure', draw: pages.figure },
  { id: 'list', name: { en: 'Points', zh: '清单' }, kinds: PAGES, about: 'title and 3 to 6 numbered points; how-to, reasons, schedule, recruiting', needs: 'details', draw: pages.list },
  { id: 'blocks', name: { en: 'Blocks', zh: '几何' }, kinds: PAGES, about: 'plain figures over the words; design, music, culture, conferences', pictured: true, draw: pages.blocks },
  { id: 'hills', name: { en: 'Hills', zh: '山野' }, kinds: PAGES, about: 'hills and a sun; travel, camping, outdoors, spring', draw: pages.hills },
  { id: 'quote', name: { en: 'Quote', zh: '金句' }, kinds: ['post', 'poster', 'cover'], about: 'one sentence someone said, with who said it in brand', needs: 'sentence', draw: pages.quote },
  { id: 'invitation', name: { en: 'Card', zh: '请柬' }, kinds: ['invitation', 'poster', 'post', 'cover'], about: 'formal card, all in the middle; weddings, ceremonies, thanks', draw: pages.invitation },
  { id: 'arch', name: { en: 'Arch', zh: '拱门' }, kinds: ['invitation', 'poster', 'post', 'cover'], about: 'words in an arch; weddings, beauty, tea, openings', draw: pages.arch },
  { id: 'photo', name: { en: 'Full picture', zh: '满版图' }, kinds: [...PAGES, 'invitation'], about: 'the picture behind everything', needs: 'picture', pictured: true, draw: pages.photo },
  { id: 'gallery', name: { en: 'Picture and words', zh: '上图下文' }, kinds: [...PAGES, 'invitation'], about: 'the picture in a window with the words beside it', needs: 'picture', pictured: true, draw: pages.gallery },
  { id: 'cardPlain', name: { en: 'Plain', zh: '简洁' }, kinds: ['card'], about: 'quiet business card', draw: cardPlain },
  { id: 'cardCenter', name: { en: 'Middle', zh: '居中' }, kinds: ['card'], about: 'business card on one color', draw: cardCenter },
  { id: 'cardPattern', name: { en: 'Pattern', zh: '图案' }, kinds: ['card'], about: 'business card with geometric figures', draw: cardPattern },
  ...LOGO_FORMS.map(({ id, name, marked, draw }): Arrangement => ({ id: `logo.${id}`, name, kinds: ['logo'], about: marked ? 'logo with a mark' : 'logo of letters', marked, draw: (board, mark) => draw(board, markOf(mark) ?? MARKS[0]!) })),
]

export const arrangementOf = (id: unknown): Arrangement | undefined => ARRANGEMENTS.find((one) => one.id === id)

/** Those that can arrange these words; with a picture, those that show it. */
export const arrangementsFor = (kind: Kind, words: Words, picture: boolean): readonly Arrangement[] =>
  ARRANGEMENTS.filter(({ kinds, needs, pictured }) => kinds.includes(kind) && (picture ? pictured : needs !== 'picture') && (needs !== 'figure' || words.figure) && (needs !== 'details' || (words.details?.length ?? 0) > 2) && (needs !== 'sentence' || !(words.details?.length || words.action || words.figure || (words.subtitle && words.brand))))

/** What a page of this size most likely is. */
export function kindOf({ width, height }: Size): Kind {
  const share = width / height
  if (width === KIND_SIZES.logo.width && height === KIND_SIZES.logo.height) return 'logo'
  if (share > 1.6 && share < 1.85 && width < 1200) return 'card'
  if (share > 1.25) return 'cover'
  return share < 0.9 ? 'poster' : 'post'
}
