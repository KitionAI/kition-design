/** Looks: five colors that go together and the letters for them. A look becomes the brand of the design. */
import type { Design } from '../design/model'
import { contrast, isColor, mixed, readable } from './color'
import { isWide } from './letters'

/** What a color is for. `paper` is behind, `ink` is for words, `main` and `accent` carry the design, `soft` is a quiet area. */
export const PAINTS = ['paper', 'ink', 'main', 'accent', 'soft'] as const
export type Paint = (typeof PAINTS)[number]
export type Colors = Readonly<Record<Paint, string>>

export type Face = { fontFamily: string; fontWeight: number }
/** `wide` is for Chinese, the other for Latin letters. */
export type Faces = { display: { latin: Face; wide: Face }; text: { latin: Face; wide: Face } }

export type Look = { id: string; name: { en: string; zh: string }; colors: Colors; faces: Faces }

const face = (fontFamily: string, fontWeight = 400): Face => ({ fontFamily, fontWeight })
const plain = { latin: face('Inter'), wide: face('Screen Sans SC') }
const FACES = {
  round: { display: { latin: face('Bricolage Grotesque', 700), wide: face('Smiley Sans') }, text: plain },
  bold: { display: { latin: face('Bricolage Grotesque', 800), wide: face('Screen Sans SC', 700) }, text: plain },
  serif: { display: { latin: face('Lora', 600), wide: face('Screen Sans SC', 700) }, text: plain },
  quiet: { display: { latin: face('Source Serif 4'), wide: face('Screen Sans SC') }, text: plain },
  brush: { display: { latin: face('Lora', 700), wide: face('Ma Shan Zheng') }, text: plain },
  clean: { display: { latin: face('Inter', 800), wide: face('Screen Sans SC', 700) }, text: plain },
} satisfies Record<string, Faces>

const look = (id: string, en: string, zh: string, faces: keyof typeof FACES, [paper, ink, main, accent, soft]: readonly [string, string, string, string, string]): Look => ({ id, name: { en, zh }, colors: { paper, ink, main, accent, soft }, faces: FACES[faces] })

export const LOOKS: readonly Look[] = [
  look('harvest', 'Harvest', '秋收', 'round', ['#F6EFE2', '#23302A', '#1F5C45', '#E8742A', '#E7DABF']),
  look('signal', 'Signal', '醒目', 'bold', ['#F1EEE7', '#141414', '#C62E22', '#F2B705', '#DDD7CA']),
  look('espresso', 'Espresso', '咖啡', 'serif', ['#F6EFE4', '#3A2218', '#5A3422', '#E07A3F', '#E8D8C0']),
  look('night', 'Night', '夜色', 'clean', ['#111418', '#F4F6F1', '#B8F24A', '#6E8BFF', '#242B33']),
  look('lagoon', 'Lagoon', '海湾', 'round', ['#F1F7F8', '#0F2F4A', '#12699C', '#FF8A3D', '#CBE3EC']),
  look('berry', 'Berry', '莓果', 'round', ['#FFF3F1', '#4A1230', '#B81D5B', '#FFB238', '#F8D3D6']),
  look('meadow', 'Meadow', '草地', 'round', ['#F6F8EC', '#20341C', '#39742A', '#F6C445', '#DAE8C0']),
  look('ivory', 'Ivory', '象牙', 'quiet', ['#FAF8F3', '#1D1D1B', '#33413A', '#B08D57', '#EBE5D8']),
  look('pop', 'Pop', '跳色', 'bold', ['#FFF6DC', '#1F1C4F', '#3A3FD6', '#FF5C7A', '#FFDF85']),
  look('festival', 'Festival', '节庆', 'brush', ['#FFF5E3', '#5A0F12', '#BE1A1F', '#E9B44C', '#F6D9B2']),
  look('slate', 'Slate', '商务', 'clean', ['#F5F7FA', '#16202E', '#1F4FD8', '#12A594', '#DAE3F0']),
  look('plum', 'Plum', '梅子', 'serif', ['#F8F2F5', '#2E1A33', '#6B2D73', '#F0A050', '#E6D3E4']),
]

export const lookOf = (id: unknown): Look | undefined => LOOKS.find((one) => one.id === id)

/** Colors a person or a model names, made to be read: words on the paper, and the paper's or the ink's on the main color. */
export function sound(colors: Colors): Colors {
  const ink = readable(colors.ink, colors.paper, 7)
  const main = Math.max(contrast(colors.main, colors.paper), contrast(colors.main, ink)) >= 4.5 ? colors.main : readable(colors.main, colors.paper, 4.5)
  return { ...colors, ink, main }
}

/** `colors` for a design that has `before`: what was read there is read with them too, so nothing has to be arranged again. */
export function wearing(colors: Colors, before: Colors): Colors {
  const now = { ...sound(colors) }
  const reads = (one: Paint, other: Paint) => contrast(before[one], before[other]) >= 4.5
  for (const paint of ['main', 'accent', 'soft'] as const) {
    if (paint !== 'soft' && reads(paint, 'paper')) now[paint] = readable(now[paint], now.paper, 4.5)
    const over = contrast(before.paper, before[paint]) >= contrast(before.ink, before[paint]) ? 'paper' : 'ink'
    if (contrast(now[paint], now[over]) < 4.5) now[paint] = readable(now[paint], now[over], 4.5)
  }
  return now
}

/** A look with colors of its own, from a model's answer; `null` when they are no colors. */
export function lookWith(base: Look, told: unknown): Look | null {
  if (typeof told !== 'object' || told === null) return null
  const from = told as Record<string, unknown>
  const { paper, ink, main, accent, soft } = from
  if (!isColor(paper) || !isColor(ink) || !isColor(main) || !isColor(accent)) return null
  return { ...base, id: 'own', colors: sound({ paper, ink, main, accent, soft: isColor(soft) ? soft : mixed(paper, main, 0.14) }) }
}

export const displayFor = ({ faces }: Look, text: string): Face => (isWide(text) ? faces.display.wide : faces.display.latin)
export const textFor = ({ faces }: Look, text: string): Face => (isWide(text) ? faces.text.wide : faces.text.latin)

/** What the brand colors of a look are called in a design; they are found again by it, in either language. */
export const PAINT_NAMES: Readonly<Record<'en' | 'zh', Readonly<Record<Paint, string>>>> = {
  en: { paper: 'Background', ink: 'Words', main: 'Main', accent: 'Accent', soft: 'Quiet' },
  zh: { paper: '底色', ink: '文字色', main: '主色', accent: '点缀色', soft: '浅色' },
}

/** The brand colors of a design that has a look already; `null` when it lacks one of them. */
export function paintsOf(design: Pick<Design, 'swatches'>): Readonly<Record<Paint, string>> | null {
  const found = PAINTS.map((paint) => [paint, design.swatches.find(({ name }) => name === PAINT_NAMES.en[paint] || name === PAINT_NAMES.zh[paint])?.id] as const)
  return found.every(([, id]) => id) ? (Object.fromEntries(found) as Record<Paint, string>) : null
}
