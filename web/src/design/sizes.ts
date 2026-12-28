/** The sizes designs are made in, by what they are for. */
import type { Size } from './model'

export const SCENES = ['social', 'cover', 'print', 'screen'] as const
export type Scene = (typeof SCENES)[number]
/** `name`: the string `size.<name>` says what it is for. */
export type Preset = Size & { name: string; scene: Scene }

export const PRESETS: readonly Preset[] = [
  { name: 'portrait', scene: 'social', width: 1080, height: 1440 },
  { name: 'square', scene: 'social', width: 1080, height: 1080 },
  { name: 'story', scene: 'social', width: 1080, height: 1920 },
  { name: 'article', scene: 'cover', width: 900, height: 383 },
  { name: 'link', scene: 'cover', width: 1200, height: 630 },
  { name: 'video', scene: 'cover', width: 1280, height: 720 },
  { name: 'poster', scene: 'print', width: 1240, height: 1754 },
  { name: 'card', scene: 'print', width: 1050, height: 600 },
  { name: 'standee', scene: 'print', width: 800, height: 2000 },
  { name: 'banner', scene: 'screen', width: 1500, height: 500 },
  { name: 'slide', scene: 'screen', width: 1920, height: 1080 },
  { name: 'wallpaper', scene: 'screen', width: 1290, height: 2796 },
]

/** The least and the greatest side of a page. */
export const [LEAST_SIDE, MOST_SIDE] = [1, 20_000]
