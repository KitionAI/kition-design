/** The bottom toolbar's groups (2.1 §4.3, engine `canvas/tools.rs`): tool ids, icons, labels, shortcuts. */
import { CircleIcon, EraserIcon, FrameIcon, HandIcon, LassoIcon, LineSegmentIcon, MessageSquareIcon, MousePointer2Icon, MoveUpRightIcon, PaintBucketIcon, PenToolIcon, PencilIcon, ScalingIcon, ScissorsIcon, SectionIcon, ShapeBuilderIcon, SliceIcon, SplinePointerIcon, SquareIcon, StarIcon, StrokeWidthVariableIcon, TextOnPathIcon, TriangleIcon, TypeIcon, type IconComponent } from '@kition/tessera/icons/react'

export type ToolDef = { id: string; icon: IconComponent; label: string; shortcut: string | null }
export type ToolGroup = { key: string; flyout: string; tools: ToolDef[] }

export const TOOL_GROUPS: ToolGroup[] = [
  {
    key: 'move',
    flyout: 'Move tools',
    tools: [
      { id: 'move', icon: MousePointer2Icon, label: 'Move', shortcut: 'V' },
      { id: 'hand', icon: HandIcon, label: 'Hand tool', shortcut: 'H' },
      { id: 'scale', icon: ScalingIcon, label: 'Scale', shortcut: 'K' },
    ],
  },
  {
    key: 'frame',
    flyout: 'Frame tools',
    tools: [
      { id: 'frame', icon: FrameIcon, label: 'Frame', shortcut: 'F' },
      { id: 'section', icon: SectionIcon, label: 'Section', shortcut: 'Shift+S' },
      { id: 'slice', icon: SliceIcon, label: 'Slice', shortcut: 'S' },
    ],
  },
  {
    key: 'shape',
    flyout: 'Shape tools',
    tools: [
      { id: 'rectangle', icon: SquareIcon, label: 'Rectangle', shortcut: 'R' },
      { id: 'line', icon: LineSegmentIcon, label: 'Line', shortcut: 'L' },
      { id: 'arrow', icon: MoveUpRightIcon, label: 'Arrow', shortcut: 'Shift+L' },
      { id: 'ellipse', icon: CircleIcon, label: 'Ellipse', shortcut: 'O' },
      { id: 'polygon', icon: TriangleIcon, label: 'Polygon', shortcut: null },
      { id: 'star', icon: StarIcon, label: 'Star', shortcut: null },
    ],
  },
  {
    key: 'pen',
    flyout: 'Drawing tools',
    tools: [
      { id: 'pen', icon: PenToolIcon, label: 'Pen', shortcut: 'P' },
      { id: 'pencil', icon: PencilIcon, label: 'Pencil', shortcut: 'Shift+P' },
      { id: 'shapeBuilder', icon: ShapeBuilderIcon, label: 'Shape builder', shortcut: 'Shift+M' },
    ],
  },
  {
    key: 'text',
    flyout: 'Text',
    tools: [
      { id: 'text', icon: TypeIcon, label: 'Text', shortcut: 'T' },
      { id: 'textOnPath', icon: TextOnPathIcon, label: 'Text on a path', shortcut: null },
    ],
  },
  { key: 'comment', flyout: 'Comment', tools: [{ id: 'comment', icon: MessageSquareIcon, label: 'Comment', shortcut: 'C' }] },
]

export const ALL_TOOLS: ToolDef[] = TOOL_GROUPS.flatMap((group) => group.tools)

/** The vector edit pill's tools (2.1 §4.6) by the engine's ids, when its `vectorEdit` query does not list them. */
export const VECTOR_TOOLS: Array<ToolDef> = [
  { id: 'move', icon: MousePointer2Icon, label: 'Move', shortcut: 'V' },
  { id: 'pen', icon: PenToolIcon, label: 'Pen', shortcut: 'P' },
  { id: 'bend', icon: SplinePointerIcon, label: 'Bend', shortcut: null },
  { id: 'paint', icon: PaintBucketIcon, label: 'Paint bucket', shortcut: 'Shift+B' },
  { id: 'lasso', icon: LassoIcon, label: 'Lasso', shortcut: 'Q' },
  { id: 'cut', icon: ScissorsIcon, label: 'Cut', shortcut: 'X' },
  { id: 'eraser', icon: EraserIcon, label: 'Eraser', shortcut: 'Shift+E' },
  { id: 'width', icon: StrokeWidthVariableIcon, label: 'Variable width', shortcut: 'Shift+W' },
]

/** Upstream's zoom steps (2.5 §20). */
export const ZOOM_STEPS = [0.02, 0.03, 0.06, 0.13, 0.25, 0.5, 1, 2, 4, 8, 16, 32, 64, 128, 256]
export const MIN_ZOOM = 0.02
export const MAX_ZOOM = 256

export function zoomStep(zoom: number, direction: 1 | -1) {
  if (direction > 0) return ZOOM_STEPS.find((step) => step > zoom * 1.001) ?? MAX_ZOOM
  return [...ZOOM_STEPS].reverse().find((step) => step < zoom * 0.999) ?? MIN_ZOOM
}
