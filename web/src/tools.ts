/** The tools of the rail. A picture has none to draw with: it is chosen, and lies in the middle. */
import type { RailTool, Strings } from '@kition/base/editor'
import { CircleIcon, FrameIcon, HandIcon, HeartIcon, ImageIcon, MinusIcon, MousePointerIcon, MoveRightIcon, QrCodeIcon, SquareIcon, StarIcon, TriangleIcon, TypeIcon, type IconComponent } from '@kition/tessera/icons/react'
import { TOOL_KEYS } from './menus'
import { SHAPES, type Shape, type Tool } from './view/view'

const SHAPE_ICONS: Readonly<Record<Shape, IconComponent>> = { rect: SquareIcon, ellipse: CircleIcon, triangle: TriangleIcon, star5: StarIcon, heart: HeartIcon, rightArrow: MoveRightIcon, line: MinusIcon }
/** The slot the shapes share. */
const SHAPE_SLOT = 1

export type RailId = Tool | 'image'

export function railTools(t: Strings | ((key: string) => string)): readonly (RailTool & { id: RailId })[] {
  const tool = (id: RailId, label: string, icon: IconComponent, more: Partial<RailTool> = {}): RailTool & { id: RailId } => ({ label: t(label), icon, shortcut: id === 'image' ? null : (TOOL_KEYS[id] ?? null), ...more, id })
  return [
    tool('select', 'tool.select', MousePointerIcon, { section: 0 }),
    tool('hand', 'tool.hand', HandIcon, { section: 0 }),
    tool('text', 'tool.text', TypeIcon, { section: 1 }),
    tool('image', 'tool.image', ImageIcon, { section: 1 }),
    ...SHAPES.map((shape) => tool(`shape.${shape}`, `shape.${shape}`, SHAPE_ICONS[shape], { section: 1, group: SHAPE_SLOT })),
    tool('frame', 'tool.frame', FrameIcon, { section: 1 }),
    tool('code', 'tool.code', QrCodeIcon, { section: 1 }),
  ]
}
