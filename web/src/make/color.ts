/** Colors as numbers: how well one is read on another, and the nearest one that is. */

type Parts = readonly [number, number, number]

export const isColor = (value: unknown): value is string => typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value)

const partsOf = (rgb: string): Parts => [1, 3, 5].map((at) => parseInt(rgb.slice(at, at + 2), 16)) as unknown as Parts
const written = (parts: readonly number[]): string => `#${parts.map((part) => Math.round(Math.min(255, Math.max(0, part))).toString(16).padStart(2, '0')).join('')}`.toUpperCase()

/** How bright a color is, 0 to 1 (WCAG 2). */
export function brightness(rgb: string): number {
  const [r, g, b] = partsOf(rgb).map((part) => {
    const share = part / 255
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4
  }) as unknown as Parts
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

/** How well one color is read on the other, 1 to 21 (WCAG 2). */
export function contrast(one: string, other: string): number {
  const [light, dark] = [brightness(one), brightness(other)].sort((a, b) => b - a) as [number, number]
  return (light + 0.05) / (dark + 0.05)
}

/** `share` of the way from one color to the other. */
export function mixed(one: string, other: string, share: number): string {
  const [from, to] = [partsOf(one), partsOf(other)]
  return written(from.map((part, at) => part + ((to[at] ?? part) - part) * share))
}

/** `color`, or the nearest one towards black or white that is read on `ground` at least so well. */
export function readable(color: string, ground: string, least: number): string {
  if (contrast(color, ground) >= least) return color
  const end = contrast('#000000', ground) > contrast('#FFFFFF', ground) ? '#000000' : '#FFFFFF'
  for (let share = 0.1; share < 1; share += 0.1) {
    const nearer = mixed(color, end, share)
    if (contrast(nearer, ground) >= least) return nearer
  }
  return end
}
