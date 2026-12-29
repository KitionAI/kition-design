/**
 * The menus after File: rows of the engine's commands, which act on what is chosen or ask what they need
 * (`Bindings`), and rows the editor runs itself (`kit:`).
 */
import type { MenuRow } from '@kition/base/editor'
import { ALIGNMENTS, ORDERS, type Alignment } from './view/actions'
import { SHAPES, type Tool } from './view/view'

type T = (key: string) => string
export type OwnCommand = 'edit.copy' | 'edit.paste' | 'edit.selectAll' | `tool.${Tool}` | `arrange.${Alignment}` | 'arrange.distributeAcross' | 'arrange.distributeDown' | 'view.layers' | 'view.more' | 'view.zoomToSelection' | 'view.zoomIn' | 'view.zoomOut' | 'view.zoomToFit'

const [EDIT, INSERT, PAGE, ARRANGE, VIEW] = [['Edit'], ['Insert'], ['Page'], ['Arrange'], ['View']]
const own = (path: readonly string[], label: string, name: OwnCommand, shortcut: string | null = null): MenuRow => ({ path, label, command: `kit:${name}`, shortcut })
/** A row of an engine's command, by the title it has there. */
const engine = (path: readonly string[], label: string, command: string, shortcut: string | null = null): MenuRow => ({ path, label, command, shortcut })
const line = (path: readonly string[]): MenuRow => ({ path, label: '', command: '---' })

const ORDER_ROWS = { bringToFront: ['Bring to front', 'Cmd+Shift+]'], bringForward: ['Bring forward', 'Cmd+]'], sendBackward: ['Send backward', 'Cmd+['], sendToBack: ['Send to back', 'Cmd+Shift+['] } as const

/** The keys of the tools. */
export const TOOL_KEYS: Readonly<Partial<Record<Tool, string>>> = { select: 'V', hand: 'H', text: 'T', frame: 'F', 'shape.rect': 'R', 'shape.ellipse': 'O', 'shape.line': 'L' }

export function menuRows(t: T): readonly MenuRow[] {
  const alignPath = ['Arrange', 'Align']
  const tool = (name: Tool, label: string, path: readonly string[] = INSERT) => own(path, t(label), `tool.${name}`, TOOL_KEYS[name] ?? null)
  return [
    engine(EDIT, 'Undo', 'edit.undo', 'Cmd+Z'),
    engine(EDIT, 'Redo', 'edit.redo', 'Cmd+Shift+Z'),
    line(EDIT),
    own(EDIT, t('copy'), 'edit.copy', 'Cmd+C'),
    own(EDIT, t('paste'), 'edit.paste', 'Cmd+V'),
    engine(EDIT, 'Duplicate', 'edit.duplicate', 'Cmd+D'),
    engine(EDIT, 'Delete', 'edit.delete', 'Delete'),
    line(EDIT),
    own(EDIT, t('selectAll'), 'edit.selectAll', 'Cmd+A'),
    line(EDIT),
    engine(EDIT, 'Find…', 'edit.find', 'Cmd+F'),
    engine(EDIT, 'Replace…', 'edit.replace', 'Cmd+Alt+F'),
    tool('text', 'tool.text'),
    engine(INSERT, 'Image', 'image.add'),
    ...SHAPES.map((shape) => tool(`shape.${shape}`, `shape.${shape}`, ['Insert', 'Shape'])),
    tool('frame', 'tool.frame'),
    tool('code', 'tool.code'),
    line(INSERT),
    engine(INSERT, 'New page', 'page.insert'),
    engine(PAGE, 'Another size', 'page.adapt'),
    engine(ARRANGE, 'Group', 'arrange.group', 'Cmd+G'),
    engine(ARRANGE, 'Ungroup', 'arrange.ungroup', 'Cmd+Shift+G'),
    line(ARRANGE),
    ...ORDERS.map((order) => engine(ARRANGE, ORDER_ROWS[order][0], `arrange.${order}`, ORDER_ROWS[order][1])),
    line(ARRANGE),
    ...ALIGNMENTS.map(({ name }) => own(alignPath, t(`arrange.${name}`), `arrange.${name}`)),
    line(alignPath),
    own(alignPath, t('arrange.distributeAcross'), 'arrange.distributeAcross'),
    own(alignPath, t('arrange.distributeDown'), 'arrange.distributeDown'),
    own(VIEW, t('showLayers'), 'view.layers'),
    own(VIEW, t('bar.more'), 'view.more'),
    line(VIEW),
    own(VIEW, t('zoomIn'), 'view.zoomIn', 'Cmd+='),
    own(VIEW, t('zoomOut'), 'view.zoomOut', 'Cmd+-'),
    own(VIEW, t('zoomToFit'), 'view.zoomToFit', 'Cmd+0'),
    own(VIEW, t('zoomToSelection'), 'view.zoomToSelection', 'Shift+2'),
  ]
}

/** What is left of them where nothing may be changed. */
export const LOOKING: ReadonlySet<string> = new Set(['kit:edit.copy', 'kit:edit.selectAll', 'edit.find'])

/** Commands with ids the person does not see: their panels and handles run them, and no list offers them. */
const FOR_PANELS = /^(layer|swatch|style)\.|\.set$|^(page\.(rename|move)|edit\.steps|arrange\.(align|distribute)|file\.(inspect|render)|font\.list)$/
export const isForPanels = (command: string): boolean => FOR_PANELS.test(command)

/** The keys of the canvas, for the list of shortcuts. */
export const SHORTCUTS: readonly { group: string; label: string; keys: readonly string[] }[] = [
  { group: 'keys.tools', label: 'tool.select', keys: ['V'] },
  { group: 'keys.tools', label: 'tool.hand', keys: ['H'] },
  { group: 'keys.tools', label: 'tool.text', keys: ['T'] },
  { group: 'keys.tools', label: 'tool.frame', keys: ['F'] },
  { group: 'keys.tools', label: 'shape.rect', keys: ['R'] },
  { group: 'keys.tools', label: 'shape.ellipse', keys: ['O'] },
  { group: 'keys.tools', label: 'shape.line', keys: ['L'] },
  { group: 'keys.canvas', label: 'keys.pan', keys: ['Space'] },
  { group: 'keys.canvas', label: 'keys.nudge', keys: ['Left', 'Right', 'Up', 'Down'] },
  { group: 'keys.canvas', label: 'keys.next', keys: ['Tab'] },
  { group: 'keys.canvas', label: 'keys.enter', keys: ['Enter'] },
  { group: 'keys.canvas', label: 'keys.leave', keys: ['Escape'] },
  { group: 'keys.canvas', label: 'selectAll', keys: ['Cmd+A'] },
  { group: 'keys.canvas', label: 'copy', keys: ['Cmd+C'] },
  { group: 'keys.canvas', label: 'paste', keys: ['Cmd+V'] },
  { group: 'keys.canvas', label: 'keys.bold', keys: ['Cmd+B'] },
]
