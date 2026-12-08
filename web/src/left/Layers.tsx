/**
 * The Layers section (2.2, `layers.rs` `layers`): the header with Search layers, the filter row,
 * and the tree, Tessera's `TreeView` (virtual, rows 32 tall at a 38 pitch): icons per kind,
 * disclosure (Alt: the whole subtree), selection with Shift and Cmd ranges (the engine holds the
 * selection; the tree's own keys are off, the arrows are Design's), rename in place by
 * double-click (Tab goes on to the next row), the eye and padlock (a press dragged across rows
 * sweeps them, one step), the pointer drag to reorder and reparent (25/50/75 % zones, hold to open,
 * auto-scroll, a floating label, drop on a page row; what takes a drop and where it lands come from
 * `query('layers.dropInfo')`), the context menu, and the hover shared with the canvas (a hovered row
 * outlines its layer through `setHover`; the canvas's hover, `inspect().hover`, outlines its row).
 */
import { useRenameLease } from '../kit/leases'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent } from 'react'
import { useDesignKit, useQuery } from '../kit/hooks'
import { useUiRequest } from '../kit/requests'
import { SearchIcon } from '@kition/tessera/icons/react'
import { EyeButton, IconButton, toast, TreeView, type ListDropOver, type ListDropTarget, type ListHandle, type ListPointerDragOptions, type ListRow, type ListSelectHow } from '@kition/tessera/ui'
import { ScrollBar } from '../ui/ScrollBar'
import { openContextMenu } from '../menus/contextMenuStore'
import { devRefuses } from './dev'
import { SearchRow } from './fields'
import { leftState, setLeft, toggleExpanded, useLeft } from './store'
import { buildTree, kindLabel, listRows, matchingRows, type DropInfo, type DropRow, type DropSpot, type LayersAnswer, type Row, type Tree } from './tree'

const ROW = 32
const PITCH = 38
const HOLD_MS = 600

type Sweep = { lock: boolean; on: boolean; ids: number[] }

/**
 * The layer the canvas hovers: `inspect().hover` when the document opened or changed, then each
 * engine answer that changes it (`canvas.hover`; a hover over the canvas answers new overlays but
 * no new revision, so kit-editor's `inspect` keeps the old one).
 */
function useCanvasHover(): number | null {
  const { inspect } = useDesignKit()
  const [hover, setHover] = useState<number | null>(null)
  const known = typeof inspect.hover === 'number' ? inspect.hover : null
  useEffect(() => setHover(known), [known])
  useUiRequest('canvas.hover', (data) => {
    const id = (data as { id?: unknown } | null)?.id
    setHover(typeof id === 'number' ? id : null)
  })
  return hover
}

export function Layers() {
  const designKit = useDesignKit()
  const nameLease = useRenameLease(designKit.editor.host, designKit.doc)
  const { t, run, inspect, readOnly } = designKit
  const left = useLeft()
  const filter = left.layerFilter.trim().toLowerCase()
  const filtering = filter !== ''
  const expandedList = useMemo(() => [...left.expanded].sort((a, b) => a - b), [left.expanded])
  const answer = useQuery<LayersAnswer>('layers', filtering ? { all: true } : { expanded: expandedList })
  // The last tree stays while the next answer is on its way.
  const last = useRef<{ answer: LayersAnswer; tree: Tree } | null>(null)
  if (answer && last.current?.answer !== answer) last.current = { answer, tree: buildTree(answer) }
  const tree = last.current?.answer.page === inspect.page || !answer ? last.current?.tree ?? null : null
  const rows = useMemo(() => (tree ? (filtering ? matchingRows(tree, filter) : listRows(tree, left.expanded)) : []), [tree, filtering, filter, left.expanded])
  // The listed rows now, for drags and sweeps that outlive a render (hold-to-open adds rows).
  const rowsNow = useRef(rows)
  rowsNow.current = rows
  const selection = inspect.selection
  const selected = useMemo(() => new Set(selection), [selection])
  const dev = designKit.ui.rightTab === 'inspect'
  const canvasHover = useCanvasHover()
  // The row under the pointer is the shared hover: the canvas outlines its layer.
  const hovering = useRef<number | null>(null)
  const shareHover = useCallback(
    (id: number | null) => {
      if (hovering.current === id) return
      hovering.current = id
      void designKit.invoke<boolean>('setHover', id == null ? '' : String(id)).then(
        (changed) => {
          if (changed) designKit.tools.refresh()
        },
        () => undefined,
      )
    },
    [designKit],
  )

  // The tree is Tessera's TreeView; `scroller` is its list element (the box that scrolls), for the
  // overlay scroll bar and the sweeps.
  const wrap = useRef<HTMLDivElement>(null)
  const scroller = useRef<HTMLElement | null>(null)
  const list = useRef<ListHandle>(null)
  useLayoutEffect(() => {
    scroller.current = wrap.current?.querySelector<HTMLElement>('.kui-list') ?? null
  })

  // Reveal a new selection once: open its ancestors and scroll its row into view.
  const scrollTo = useRef<number | null>(null)
  const selectionKey = selection.join(',')
  useEffect(() => {
    if (!tree || selectionKey === leftState().seenSelection) return
    // Not listed yet: the answer for this selection (its ancestors open) is on its way.
    if (selection.some((id) => !tree.byId.has(id))) return
    const expanded = new Set(leftState().expanded)
    for (const id of selection) for (const a of tree.byId.get(id)?.ancestors ?? []) expanded.add(a)
    setLeft({ expanded, seenSelection: selectionKey })
    scrollTo.current = selection[0] ?? null
  }, [selection, selectionKey, tree])
  useLayoutEffect(() => {
    const id = scrollTo.current ?? leftState().rename?.id ?? null
    if (id == null || !rows.some((row) => row.id === id)) return
    scrollTo.current = null
    list.current?.scrollTo(String(id))
  }, [rows])

  // Engine requests: rename the topmost listed of `ids` (Cmd+R, F2), collapse all (Alt+L).
  const startRename = useCallback(
    (ids: number[]) => {
      if (designKit.readOnly || !tree || devRefuses(designKit, 'object.rename')) return
      const expanded = new Set(leftState().expanded)
      for (const id of ids) for (const a of tree.byId.get(id)?.ancestors ?? []) expanded.add(a)
      const listed = filtering ? matchingRows(tree, filter) : listRows(tree, expanded)
      const id = listed.map((row) => row.id).find((row) => ids.includes(row))
      if (id == null) return
      void nameLease.open(id, () => {
        designKit.ui.setLeftTab('file')
        designKit.ui.setLeftOpen(true)
        setLeft({ expanded, rename: { id, start: true }, anchor: id, seenSelection: String(id) })
        if (selection.length !== 1 || selection[0] !== id) void run('select.set', { ids: [id] })
      })
    },
    [designKit, filter, filtering, nameLease, run, selection, tree],
  )
  // One layer renames inline here; two or more open the batch Rename layers dialog (MenusHost).
  useUiRequest('layers.rename', (data) => {
    const given = (data as { ids?: unknown } | null)?.ids
    const ids = Array.isArray(given) ? given.filter((id): id is number => typeof id === 'number') : selection
    if (ids.length === 1) startRename(ids)
  })
  useUiRequest('layer.collapseAll', () => {
    const expanded = new Set<number>()
    for (const id of selection) for (const a of tree?.byId.get(id)?.ancestors ?? []) expanded.add(a)
    setLeft({ expanded })
  })

  // Clicks: select (Shift: the listed rows from the anchor; Cmd or Shift: toggle).
  const clickRow = (row: Row, mods: { shift: boolean; command: boolean }) => {
    const order = rows.map((r) => r.id)
    const anchor = left.anchor != null && selected.has(left.anchor) ? order.indexOf(left.anchor) : -1
    const at = order.indexOf(row.id)
    let next: number[]
    let nextAnchor = row.id
    if (mods.shift && anchor >= 0 && at >= 0) {
      next = mods.command ? [...selection] : []
      for (const id of order.slice(Math.min(anchor, at), Math.max(anchor, at) + 1)) if (!next.includes(id)) next.push(id)
      nextAnchor = left.anchor ?? row.id
    } else if (mods.shift || mods.command) {
      next = selected.has(row.id) ? selection.filter((id) => id !== row.id) : [...selection, row.id]
    } else next = [row.id]
    // A click in the panel needs no reveal.
    setLeft({ anchor: nextAnchor, seenSelection: next.join(','), pagesFocus: false })
    void run('select.set', { ids: next })
  }

  // The modifiers of the last press in the tree: the tree reports a click as replace, toggle or
  // range, and Design's own rules (Shift from the anchor, Cmd or Shift toggling) need the keys.
  const mods = useRef({ shift: false, command: false })
  const select = (key: string | null, how: ListSelectHow) => {
    const row = key == null ? undefined : rows.find((r) => String(r.id) === key)
    if (!row || how === 'clear' || how === 'all') return
    if (how === 'replace') clickRow(row, { shift: false, command: false })
    else clickRow(row, mods.current.shift || mods.current.command ? mods.current : how === 'range' ? { shift: true, command: false } : { shift: false, command: true })
  }

  // Drags (Tessera's pointer drag): reorder and reparent by the engine's drop rules, hold over a
  // closed layer to open it, drop on a page row to move there. The eyes and padlocks are Tessera's
  // EyeButton: a press previews, a sweep over the rows previews each, its end is one command.
  const [refused, setRefused] = useState(false)
  const [sweep, setSweep] = useState<Sweep | null>(null)
  const drag = useRef<{
    ids: number[]
    /** What each listed row takes (`layers.dropInfo`), for the rows asked about. */
    drops: Map<number, DropRow> | null
    asked: Row[] | null
    askedKey: string
    hold: { id: number; timer: number } | null
    refused: boolean
    /** Dev Mode refused the drag: nothing lands. */
    off: boolean
    stop: () => void
  } | null>(null)
  const clearHold = () => {
    const now = drag.current
    if (now?.hold) window.clearTimeout(now.hold.timer)
    if (now) now.hold = null
  }
  const askDrops = () => {
    const now = drag.current
    if (!now) return
    const listed = rowsNow.current
    now.asked = listed
    const key = listed.map((r) => r.id).join(',')
    if (key === now.askedKey) return
    now.askedKey = key
    void designKit.query<DropInfo>('layers.dropInfo', { ids: listed.map((r) => r.id), moving: now.ids }).then(
      (answer) => {
        if (drag.current === now && now.askedKey === key) now.drops = new Map(answer.rows.map((r) => [r.id, r]))
      },
      () => undefined,
    )
  }
  // The drag that ended last: Tessera calls `onEnd` (which clears `drag`) before `onDrop`.
  const ended = useRef<typeof drag.current>(null)
  /** Where `node.reparent` puts the layers dropped at `target`, or null where it is refused. */
  const spotAt = (target: ListDropTarget, now = drag.current): DropSpot | null => {
    const info = target.key == null ? undefined : now?.drops?.get(Number(target.key))
    if (!info || info.blocked) return null
    return (target.position === 'inside' ? info.drop?.into : target.position === 'before' ? info.drop?.above : info.drop?.below) ?? null
  }
  const resolveDrop = ({ key, fraction }: ListDropOver): ListDropTarget | null => {
    const now = drag.current
    if (!now || key == null) return null
    if (now.asked !== rowsNow.current) askDrops()
    const id = Number(key)
    const info = now.drops?.get(id)
    // The dragged layers themselves take no drop; what is inside them refuses it.
    if (!info || now.ids.includes(id)) {
      clearHold()
      return null
    }
    // A container takes the middle half of its row; the top and bottom halves go above and below.
    const position = !info.blocked && info.container && fraction >= 0.25 && fraction < 0.75 ? 'inside' : info.blocked ? 'inside' : fraction < 0.5 ? 'before' : 'after'
    const target: ListDropTarget = { key, position }
    // Holding over a closed group or frame opens it, to drop deeper inside.
    const row = rowsNow.current.find((r) => r.id === id)
    if (position === 'inside' && !info.blocked && spotAt(target) && row?.hasKids && !leftState().expanded.has(id)) {
      if (now.hold?.id !== id) {
        clearHold()
        now.hold = { id, timer: window.setTimeout(() => toggleExpanded(id, true), HOLD_MS) }
      }
    } else clearHold()
    return target
  }
  const pointerDrag: ListPointerDragOptions = {
    onStart: (start) => {
      const ids = start.keys.map(Number)
      const off = devRefuses(designKit, 'node.reparent')
      const now = { ids, drops: null, asked: null, askedKey: '', hold: null, refused: false, off, stop: () => undefined }
      drag.current = now
      if (off) return
      shareHover(null)
      askDrops()
      const row = rowsNow.current.find((r) => String(r.id) === start.from)
      const label = ids.length === 1 ? (row?.name || (row ? t(kindLabel(row.kind, row.iconKey)) : '')) : t('{n} layers', { n: ids.length })
      setLeft({ drag: { from: Number(start.from), ids, label, x: start.event.clientX, y: start.event.clientY, page: null } })
      // The page row under the pointer (marked: a drop there moves the layers to that page), and
      // whether the row under it refuses the drop; the tree aims before this listener hears the pointer.
      const move = (event: PointerEvent) => {
        const pageEl = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>('[data-page-id]')
        const page = pageEl ? Number(pageEl.dataset.pageId) : null
        const box = scroller.current?.getBoundingClientRect()
        const inList = box && event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom
        if (!inList) now.refused = false
        setRefused(now.refused)
        setLeft((state) => ({ drag: state.drag ? { ...state.drag, x: event.clientX, y: event.clientY, page } : state.drag }))
      }
      window.addEventListener('pointermove', move, true)
      now.stop = () => {
        window.removeEventListener('pointermove', move, true)
      }
    },
    canDrop: (target) => {
      const now = drag.current
      if (!now || now.off) return false
      const spot = spotAt(target)
      now.refused = spot == null
      return spot != null
    },
    onDrop: (target) => {
      const now = drag.current ?? ended.current
      ended.current = null
      const spot = spotAt(target, now)
      if (now && spot && !now.off) void run('node.reparent', { ids: now.ids, ...spot })
    },
    onEnd: (dropped, end) => {
      const now = drag.current
      if (!now) return
      clearHold()
      now.stop()
      ended.current = dropped ? now : null
      if (drag.current === now) drag.current = null
      setLeft({ drag: null })
      setRefused(false)
      // Let go over a page row (not Escape, not a lost focus): the layers move to that page.
      const pageEl = end.element?.closest<HTMLElement>('[data-page-id]')
      if (dropped || end.cancelled || !pageEl || now.off) return
      const page = Number(pageEl.dataset.pageId)
      const name = pageEl.dataset.pageName ?? ''
      if (!devRefuses(designKit, 'object.moveToPage')) void run('object.moveToPage', { ids: now.ids, page }).then((done) => done != null && toast.info(t('Moved to {name}', { name })))
    },
    preview: () => <span className="design-drag-label design-r11">{leftState().drag?.label ?? ''}</span>,
  }

  // The sweep going on (`sweep` shows it): the first press sets the state every row it reaches gets.
  const sweeping = useRef<Sweep | null>(null)
  // A pointer press on an eye or padlock: its sweep ends at the release; a keyboard click has none.
  const pointerPress = useRef(false)
  const pressSwitch = (row: Row, lock: boolean) => {
    const command = lock ? 'object.toggleLock' : 'object.toggleVisible'
    if (devRefuses(designKit, command)) return
    if (!pointerPress.current) {
      void run(command, { ids: [row.id] })
      return
    }
    sweeping.current = { lock, on: lock ? !row.locked : row.visible, ids: [row.id] }
    setSweep(sweeping.current)
  }
  const sweepOver = (id: string) => {
    const now = sweeping.current
    const over = Number(id)
    if (!now || now.ids.includes(over)) return
    sweeping.current = { ...now, ids: [...now.ids, over] }
    setSweep(sweeping.current)
  }
  const endSweep = (cancelled: boolean) => {
    const now = sweeping.current
    sweeping.current = null
    pointerPress.current = false
    setSweep(null)
    if (!now || cancelled) return
    const command = now.lock ? 'object.toggleLock' : 'object.toggleVisible'
    // One row: its own state toggles (a padlock inherited from a group locks the row itself).
    if (now.ids.length === 1) void run(command, { ids: now.ids })
    else void run(command, now.lock ? { ids: now.ids, locked: now.on } : { ids: now.ids, hidden: now.on })
  }

  const toggle = async (row: Row, deep: boolean) => {
    const open = !left.expanded.has(row.id)
    if (!deep) {
      toggleExpanded(row.id)
      return
    }
    // Alt: everything inside opens or closes with it.
    const all = await designKit.query<LayersAnswer>('layers', { all: true }).catch(() => null)
    const full = all ? buildTree(all) : tree
    if (!full) return
    const ids: number[] = []
    const walk = (id: number) => {
      ids.push(id)
      for (const kid of full.children.get(id) ?? []) walk(kid)
    }
    walk(row.id)
    setLeft((now) => {
      const expanded = new Set(now.expanded)
      for (const id of ids) {
        if (open) expanded.add(id)
        else expanded.delete(id)
      }
      return { expanded }
    })
  }

  const renameId = left.rename?.id
  useEffect(() => {
    if (renameId != null && tree && !rows.some((row) => row.id === renameId) && rows.length) { nameLease.finish(); setLeft({ rename: null }) }
  }, [renameId, rows, tree])
  // A rename Tab ended (its name kept): the field's own end that may follow is not another rename.
  const tabbed = useRef<number | null>(null)
  const finishRename = (id: number, text: string | null) => {
    if (tabbed.current === id) {
      tabbed.current = null
      return
    }
    setLeft({ rename: null })
    const row = rows.find((r) => r.id === id)
    nameLease.finish(row && text != null && text !== row.name && text.trim() !== '' ? run('object.rename', { ids: [id], name: text }) : undefined)
  }

  // Tab and Shift+Tab in the rename field keep the name and go on to rename the next or previous
  // row. In the capture phase: the field keeps its keys from the tree.
  const renameTab = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab' || renameId == null || event.nativeEvent.isComposing || !(event.target instanceof HTMLInputElement)) return
    event.preventDefault()
    event.stopPropagation()
    const index = rows.findIndex((row) => row.id === renameId)
    const next = rows[index + (event.shiftKey ? -1 : 1)]
    const text = event.target.value
    const row = rows[index]
    nameLease.finish(row && text !== row.name && text.trim() !== '' ? run('object.rename', { ids: [row.id], name: text }) : undefined)
    const was = renameId
    tabbed.current = was
    window.setTimeout(() => {
      if (tabbed.current === was) tabbed.current = null
    }, 0)
    if (!next) {
      setLeft({ rename: null })
      return
    }
    setLeft({ rename: null })
    void nameLease.open(next.id, () => {
      setLeft({ rename: { id: next.id, start: true }, anchor: next.id, seenSelection: String(next.id) })
      void run('select.set', { ids: [next.id] })
    })
  }

  // Keys while the tree has the keyboard (the tree's own keys are off: the engine owns the selection).
  const keyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    const key = event.key
    if (event.target instanceof HTMLInputElement) return
    if (key === 'F10' && event.shiftKey) {
      const el = scroller.current?.querySelector<HTMLElement>(`[data-row-id='${selection[selection.length - 1]}']`) ?? (document.activeElement as HTMLElement | null)
      const rect = el?.getBoundingClientRect()
      if (rect) openContextMenu({ clientX: rect.left + 40, clientY: rect.bottom, source: 'layers' })
      event.preventDefault()
      event.stopPropagation()
      return
    }
    if (!['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(key) || event.metaKey || event.ctrlKey || event.altKey) return
    event.preventDefault()
    event.stopPropagation()
    const choose = (ids: number[], anchor: number) => {
      setLeft({ anchor, seenSelection: '' })
      void run('select.set', { ids })
    }
    const last = selection[selection.length - 1]
    const i = rows.findIndex((row) => row.id === last)
    if (i < 0) {
      const first = key === 'ArrowUp' ? rows[rows.length - 1] : key === 'ArrowDown' ? rows[0] : undefined
      if (first) choose([first.id], first.id)
      return
    }
    const row = rows[i]
    if (key === 'ArrowUp' || key === 'ArrowDown') {
      const j = key === 'ArrowUp' ? i - 1 : i + 1
      const next = rows[j]
      if (!next) return
      if (event.shiftKey) {
        const anchor = left.anchor != null && selected.has(left.anchor) ? left.anchor : row.id
        const a = Math.max(rows.findIndex((r) => r.id === anchor), 0)
        const ids = a <= j ? rows.slice(a, j + 1).map((r) => r.id) : rows.slice(j, a + 1).map((r) => r.id).reverse()
        choose(ids, anchor)
      } else choose([next.id], next.id)
    } else if (key === 'ArrowLeft') {
      if (row.hasKids && !filtering && left.expanded.has(row.id)) toggleExpanded(row.id, false)
      else if (row.parent !== tree?.page && !filtering) choose([row.parent], row.parent)
    } else if (row.hasKids && !filtering) {
      if (!left.expanded.has(row.id)) toggleExpanded(row.id, true)
      else if (rows[i + 1]?.depth === row.depth + 1) choose([rows[i + 1].id], rows[i + 1].id)
    }
  }

  // Keyboard focus follows the selection's last row while the tree has the keyboard.
  const preferred = selection[selection.length - 1]
  useLayoutEffect(() => {
    const el = scroller.current
    if (!el || !el.contains(document.activeElement) || document.activeElement instanceof HTMLInputElement || preferred == null) return
    list.current?.setActive(String(preferred))
  }, [selectionKey, rows, preferred])

  const listRowsShown: ListRow[] = rows.map((row) => {
    const isSelected = selected.has(row.id)
    const inSelected = !isSelected && row.ancestors.some((a) => selected.has(a))
    const swept = sweep?.ids.includes(row.id) ? sweep : null
    const hidden = swept && !swept.lock ? swept.on : !row.visible
    const locked = swept?.lock ? swept.on : row.locked
    const name = row.name || t(kindLabel(row.kind, row.iconKey))
    return {
      key: String(row.id),
      label: name,
      text: renameId === row.id ? row.name : name,
      depth: row.depth,
      expanded: row.hasKids && !filtering ? left.expanded.has(row.id) : undefined,
      className: 'design-layer-row',
      labelClassName: `design-layer-name ${row.bold ? 'design-s11' : 'design-r11'}`,
      style: { '--design-depth': row.depth } as CSSProperties,
      testId: `design-layer-${row.id}`,
      toggleTestId: `design-layer-toggle-${row.id}`,
      data: {
        'row-id': row.id,
        child: inSelected || undefined,
        component: row.component || row.iconKey === 'slot' || undefined,
        dimmed: row.dimmed || undefined,
        set: hidden || locked || row.lockedAbove || undefined,
        'design-prefer': row.id === preferred || undefined,
        hovered: canvasHover === row.id || undefined,
      },
      lead: (
        <span className="design-layer-icon">
          <row.icon size={14} />
        </span>
      ),
      trailing: readOnly ? undefined : (
        // Presses on the switches stay off the row (no selection, no drag), Dev Mode's too.
        <span
          className="design-layer-switches"
          onPointerDownCapture={(event) => {
            pointerPress.current = event.button === 0 && event.target instanceof Element && event.target.closest('.kui-eye:not(:disabled)') !== null
          }}
          onPointerDown={(event) => event.stopPropagation()}
        >
          {!dev || locked || row.lockedAbove ? (
            <EyeButton
              kind="lock"
              off="icon"
              role="switch"
              tooltip="none"
              visible={locked || row.lockedAbove}
              inherited={!locked && row.lockedAbove}
              disabled={dev}
              label={t('Locked')}
              tabIndex={-1}
              testId={`design-layer-lock-${row.id}`}
              onPress={() => pressSwitch(row, true)}
              sweep={{ id: String(row.id), group: 'design-layer-locks', rows: '.design-layer-row', onOver: sweepOver, onEnd: (_, cancelled) => endSweep(cancelled) }}
            />
          ) : null}
          {!dev || hidden ? (
            <EyeButton
              off="icon"
              role="switch"
              checkedWhen="off"
              tooltip="none"
              visible={!hidden}
              disabled={dev}
              label={t('Hidden')}
              tabIndex={-1}
              testId={`design-layer-eye-${row.id}`}
              onPress={() => pressSwitch(row, false)}
              sweep={{ id: String(row.id), group: 'design-layer-eyes', rows: '.design-layer-row', onOver: sweepOver, onEnd: (_, cancelled) => endSweep(cancelled) }}
            />
          ) : null}
        </span>
      ),
    }
  })

  const dragging = left.drag

  return (
    <>
      <div className="design-left-header" data-testid="design-layers-header">
        <span className="design-left-header-title">{t('Layers')}</span>
        <IconButton size="2xs" icon={SearchIcon} label={t('Search layers')} className="design-left-header-button" style={{ right: 10 }} data-tip={t('Search layers')} pressed={left.layerSearch} data-testid="design-layers-search" onClick={() => setLeft((now) => ({ layerSearch: !now.layerSearch, layerFilter: '' }))} tooltip="none" />
      </div>
      {left.layerSearch ? <SearchRow value={left.layerFilter} placeholder={t('Find layers')} onChange={(value) => setLeft({ layerFilter: value })} onClose={() => setLeft({ layerSearch: false, layerFilter: '' })} testId="design-layers-filter" /> : null}
      <div
        ref={wrap}
        className="design-layers-wrap"
        onPointerDownCapture={(event) => {
          mods.current = { shift: event.shiftKey, command: event.metaKey || event.ctrlKey }
        }}
        onKeyDownCapture={renameTab}
      >
        <TreeView
          handle={list}
          label={t('Layers')}
          className="design-layers-scroll design-scroll-hidden"
          rows={listRowsShown}
          rowHeight={ROW}
          rowPitch={PITCH}
          virtual
          indent={16}
          selection="multiple"
          selected={selection.map(String)}
          onSelect={(_keys, { key, how }) => select(key, how)}
          active={preferred != null ? String(preferred) : null}
          keys={false}
          onKeyDown={keyDown}
          onToggle={(key, _open, { deep }) => {
            const row = rows.find((r) => String(r.id) === key)
            if (row) void toggle(row, deep)
          }}
          onActivate={(key, event) => {
            // A double-click: on the icon, select the layer and zoom to it (the Shift+click range's
            // anchor); elsewhere, rename it.
            if (event.type !== 'dblclick') return
            const id = Number(key)
            if ((event.target as Element).closest('.design-layer-icon')) {
              setLeft({ anchor: id, seenSelection: String(id), pagesFocus: false })
              void run('select.set', { ids: [id] }).then(() => designKit.viewTo('view.zoomSelection'))
              return
            }
            if (!readOnly && !devRefuses(designKit, 'object.rename')) void nameLease.open(id, () => setLeft({ rename: { id, start: true } }))
          }}
          onContextMenu={(key, event) => {
            const id = Number(key)
            const point = 'clientX' in event ? { clientX: event.clientX, clientY: event.clientY } : (() => {
              const rect = (event.target as Element).getBoundingClientRect()
              return { clientX: rect.left + 40, clientY: rect.bottom }
            })()
            openContextMenu({ ...point, source: 'layers', ids: selected.has(id) ? selection : [id] })
          }}
          renaming={renameId != null ? String(renameId) : null}
          onRename={(key, text) => finishRename(Number(key), text)}
          renameTestId="design-layer-rename"
          renameLabel={t('Layer name')}
          dropPositions="any"
          resolveDrop={resolveDrop}
          pointerDrag={readOnly ? undefined : pointerDrag}
          onHover={(key) => {
            if (!leftState().drag) shareHover(key == null ? null : Number(key))
          }}
          onBackgroundClick={() => {
            if (rows.length) void run('edit.deselectAll', {})
          }}
          empty={tree && (filtering || !readOnly) ? <span className="design-layers-empty">{filtering ? t('No matching layers') : t('Add a frame (F) or a shape (R) to get started')}</span> : undefined}
          // Design's own drag marks: refused where the engine takes no drop (the cursor says so).
          data={{ dragging: dragging ? (refused ? 'refused' : 'true') : undefined }}
          testId="design-layers"
        />
      </div>
      <ScrollBar target={scroller} testId="design-layers-scrollbar" />
    </>
  )
}
