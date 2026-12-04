/**
 * The main menu's model, for the logo's menu and kit-editor's top bar alike: the rows
 * (`catalog.ts`), their translated labels, shortcuts and check marks, and how a row runs.
 */
import { useMemo, useRef } from 'react'
import { catalogTabs, fileMenu, SHARED_LABELS, type FrameTab, type MenuRow } from '@kition/sdk/editor'
import { useDesignKit, useQuery } from '../kit/hooks'
import { checkedIds, KIT_COMMAND_PREFIX, kitId, menuRows, TOGGLES, VIEWER_COMMANDS, VIEW_MENUS, type EngineRow } from './catalog'
import { isImported, SAVE_AS_DESIGN } from './saveAsDesign'
import { own as ownText } from './strings'
import { prettyShortcut } from '../ui/shortcuts'
import { runMenuCommand } from './invoke'
import { useKitShortcuts, useShortcuts } from './keymap'

export type MenuModel = {
  /** Rows in order, labels translated; `shortcut` in kit notation (`Cmd+Shift+Z`). */
  rows: MenuRow[]
  /** Display shortcuts (`⇧⌘Z`) by upstream id. */
  shown: ReadonlyMap<string, string>
  /** Toggles that are on, by upstream id. */
  checked: ReadonlySet<string>
}

/** The upstream id of a row (`kit:view.zoomIn` → `view.zoomIn`). */
export const rowId = (row: MenuRow) => kitId(row.command) ?? row.command

/** The File menu's rows of KitCommon 1.0 (CM-S1): `fileMenu` places them; the File menu's other rows are the kit's own. */
const COMMON_FILE_ROWS: ReadonlySet<string> = new Set(['file.newFromTemplate', 'file.import', 'file.place', 'file.saveCopy', 'file.export', 'file.print', 'file.properties'])

/**
 * Engine File rows the File menu leaves out: Rename names the design inside the file, which no
 * panel shows, beside the host's Rename of the file itself; agents still run `file.rename`.
 */
const LEFT_OUT_FILE_ROWS: ReadonlySet<string> = new Set(['file.rename'])

/** The engine's catalog never changes: kept once answered, so a menu opened later draws whole at once. */
let knownRows: EngineRow[] | null = null

export function useMenuModel(): MenuModel {
  const { strings, editor, readOnly } = useDesignKit()
  const answered = useQuery<EngineRow[]>('menus')
  if (answered) knownRows = answered
  const engine = answered ?? knownRows
  const checkedAnswer = useQuery<{ ids: string[] }>('checked')
  const prefs = useQuery<Record<string, unknown>>('prefs')
  const shown = useShortcuts()
  const keys = useKitShortcuts()
  const rows = useMemo(() => {
    const all = menuRows(engine ?? []).map((row) => {
      if (row.command === '---') return row
      const id = kitId(row.command) ?? row.command
      // A shared action's label is the shared string (KitCommon CM-T1).
      const shared = SHARED_LABELS[id]
      return { ...row, label: shared ? editor.t(shared) : strings.menuLabel(id, row.label), shortcut: keys.get(id) ?? null }
    })
    // The File menu (CM-S1): the shared rows in their order and the kit's own rows in their group.
    const own = all.filter((row) => row.path[0] === 'File' && row.path.length === 1 && row.command !== '---' && !COMMON_FILE_ROWS.has(row.command) && !LEFT_OUT_FILE_ROWS.has(row.command)).map((row) => ({ label: row.label, command: row.command, shortcut: row.shortcut ?? null }))
    // An imported file (`.fig`, `.sketch`) is not edited in place: Save as Kition design (G5).
    if (isImported(editor.host.init.document.path)) own.unshift({ label: ownText({ strings }, SAVE_AS_DESIGN), command: `${KIT_COMMAND_PREFIX}${SAVE_AS_DESIGN}`, shortcut: null })
    const file = fileMenu(editor, { own }).map((row) => (row.command === '---' ? row : { ...row, shortcut: keys.get(row.command) ?? row.shortcut ?? null }))
    const rows = [...file, ...all.filter((row) => row.path[0] !== 'File')]
    return readOnly ? rows.filter(row => VIEWER_COMMANDS.has(rowId(row))) : rows
    // `editor` is a new object after every engine answer: the menu follows its commands and host.
  }, [editor.byId, editor.host, editor.t, engine, keys, strings, readOnly])
  const checked = useMemo(() => checkedIds(checkedAnswer?.ids, prefs), [checkedAnswer, prefs])
  return { rows, shown, checked }
}

/**
 * kit-editor's top-bar menus from the same model as the main menu: the same rows, shortcuts (in
 * display form) and checks, and the same entry point (`runMenuCommand`), so a dialog opens the same way from both.
 */
export function useMenuTabs(): FrameTab[] {
  const designKit = useDesignKit()
  const latest = useRef(designKit)
  latest.current = designKit
  const { rows, shown, checked } = useMenuModel()
  // The top bar draws a row's shortcut as given: the display form, as the main menu and the
  // shortcuts dialog write it (⌥⌘G on a Mac, Ctrl+Alt+G elsewhere).
  const barRows = useMemo(() => rows.map((row) => (row.command === '---' || !row.shortcut ? row : { ...row, shortcut: shown.get(rowId(row)) ?? prettyShortcut(row.shortcut) })), [rows, shown])
  const run = useMemo(() => (command: string) => runMenuCommand(latest.current, command), [])
  const isChecked = useMemo(
    () => (command: string) => {
      const id = kitId(command) ?? command
      return TOGGLES.has(id) ? checked.has(id) : undefined
    },
    [checked],
  )
  return useMemo(() => catalogTabs(barRows, { phrase: designKit.strings.phrase, view: VIEW_MENUS, onCommand: run, onKitCommand: run, checked: isChecked }), [barRows, designKit.strings.phrase, isChecked, run])
}
