/** The sizes designs are made in, by what they are for. */
import type { Size } from './model'

export const SCENES = ['social', 'cover', 'print', 'screen'] as const
export type Scene = (typeof SCENES)[number]
/** `name`: the string `size.<name>` says what it is for. `paper`: how large it is printed, in millimeters. */
export type Preset = Size & { name: string; scene: Scene; paper?: Size }

/**
 * A size on paper. A page is measured in points, 72 to an inch, and a PDF of it is as large as that: a page of
 * so many pixels as a printer wants would be printed several times as large as was meant.
 */
const paper = (width: number, height: number) => {
  const points = (length: number) => Math.round((length / 25.4) * 72)
  return { width: points(width), height: points(height), paper: { width, height } }
}

export const PRESETS: readonly Preset[] = [
  { name: 'portrait', scene: 'social', width: 1080, height: 1440 },
  { name: 'square', scene: 'social', width: 1080, height: 1080 },
  { name: 'story', scene: 'social', width: 1080, height: 1920 },
  { name: 'article', scene: 'cover', width: 900, height: 383 },
  { name: 'link', scene: 'cover', width: 1200, height: 630 },
  { name: 'video', scene: 'cover', width: 1280, height: 720 },
  { name: 'poster', scene: 'print', ...paper(297, 420) },
  { name: 'card', scene: 'print', ...paper(88.9, 50.8) },
  { name: 'standee', scene: 'print', ...paper(800, 2000) },
  { name: 'banner', scene: 'screen', width: 1500, height: 500 },
  { name: 'slide', scene: 'screen', width: 1920, height: 1080 },
  { name: 'wallpaper', scene: 'screen', width: 1290, height: 2796 },
]

/** The least and the greatest side of a page. */
export const [LEAST_SIDE, MOST_SIDE] = [1, 20_000]

/** The pixels for each point that a picture of a page is printed well with: about 300 to an inch, as far as a picture has so many. */
export function scaleOf({ width, height }: Size): number | null {
  if (!PRESETS.some((one) => one.paper && one.width === width && one.height === height)) return null
  return Math.max(1, Math.min(4, Math.floor(Math.sqrt(100_000_000 / (width * height)))))
}
