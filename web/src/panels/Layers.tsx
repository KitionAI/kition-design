/** The layers of the page that is worked on, the one in front first. */
import { useMemo, useState, type ReactNode } from 'react'
import { ContextMenu, EyeButton, Panel } from '@kition/sdk/editor'
import { TreeView, type ListRow } from '@kition/tessera/ui'
import { FrameIcon, GroupIcon, ImageIcon, QrCodeIcon, SquareIcon, TypeIcon, type IconComponent } from '@kition/tessera/icons/react'
import { besides, outermost, type Layer, type LayerKind } from '../design/model'
import { activePage } from '../view/add'
import { choose } from '../view/view'
import { useView, useVisual } from '../visual'

const ICONS: Readonly<Record<LayerKind, IconComponent>> = { frame: FrameIcon, group: GroupIcon, shape: SquareIcon, text: TypeIcon, image: ImageIcon, code: QrCodeIcon }

export function Layers({ menu }: { menu: () => ReactNode }) {
  const visual = useVisual()
  const { design, view, run, readOnly, t } = visual
  const selected = useView((now) => now.selected)
  useView((now) => now.page)
  const page = activePage(visual)
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set())
  const [renaming, setRenaming] = useState<string | null>(null)
  const [asked, setAsked] = useState<{ x: number; y: number } | null>(null)

  /** What is open: what the person opened, and all that a chosen layer lies in. */
  const shown = useMemo(() => {
    const all = new Set(open)
    for (const id of selected) for (let layer = design.layers.get(design.layers.get(id)?.parent ?? ''); layer; layer = design.layers.get(layer.parent)) all.add(layer.id)
    return all
  }, [design, open, selected])

  const rows = useMemo(() => {
    const all: ListRow[] = []
    const add = (layers: readonly Layer[], depth: number) => {
      for (const layer of [...layers].reverse()) {
        const { id, kind, name, text, hidden, locked, layers: inner } = layer
        const expanded = shown.has(id)
        // A text nobody named is told by its words.
        const label = kind === 'text' && text ? text.split('\n')[0] || name : name
        const set = (look: Record<string, boolean>) => void run('layer.set', { ids: [id], ...look })
        all.push({
          key: id,
          label,
          text: label,
          renameText: name,
          icon: ICONS[kind],
          depth,
          muted: hidden,
          testId: 'visual-layer',
          data: { 'data-layer': id, 'data-kind': kind, 'data-hidden': hidden, 'data-locked': locked },
          ...(inner.length ? { expanded } : {}),
          trailing: readOnly ? undefined : (
            <>
              <EyeButton kind="lock" visible={locked} label={t(locked ? 'layer.unlock' : 'layer.lock')} onPress={() => set({ locked: !locked })} tabIndex={-1} testId="visual-layer-lock" />
              <EyeButton visible={!hidden} label={t(hidden ? 'layer.show' : 'layer.hide')} onPress={() => set({ hidden: !hidden })} tabIndex={-1} testId="visual-layer-eye" />
            </>
          ),
        })
        if (expanded) add(inner, depth + 1)
      }
    }
    add(page?.layers ?? [], 0)
    return all
  }, [page, readOnly, run, shown, t])

  /** Where layers let go of there go: into what holds `target`, or into itself. */
  const goal = (keys: readonly string[], key: string | null, position: 'before' | 'after' | 'inside') => {
    const target = design.layers.get(key ?? '')
    if (!page) return null
    if (!target) return { parent: page.id, index: 0 }
    for (let holder: Layer | undefined = target; holder; holder = design.layers.get(holder.parent)) if (keys.includes(holder.id)) return null
    if (position === 'inside') return target.kind === 'frame' || target.kind === 'group' ? { parent: target.id } : null
    // The list has the front first, the design the back; and the place is counted without what moves.
    const others = besides(design, target).filter(({ id }) => !keys.includes(id))
    const at = others.findIndex(({ id }) => id === target.id)
    return { parent: target.parent, index: position === 'before' ? at + 1 : at }
  }
  const inOrder = (keys: readonly string[]) => {
    const order = [...rows].reverse().map(({ key }) => key)
    return outermost(design, [...keys].sort((one, other) => order.indexOf(one) - order.indexOf(other))).map(({ id }) => id)
  }

  return (
    <Panel side="left" width={240} title={t('panel.layers')} testId="visual-layers">
      <TreeView
        label={t('panel.layers')}
        rows={rows}
        selection="multiple"
        selected={selected}
        onSelect={(ids) => choose(view, design, ids)}
        onToggle={(id, expanded) =>
          setOpen((now) => {
            const next = new Set(now)
            if (expanded) next.add(id)
            else next.delete(id)
            return next
          })
        }
        renaming={renaming}
        renameLabel={t('name')}
        renameTestId="visual-layer-rename"
        {...(readOnly ? {} : { onRenameRequest: setRenaming })}
        onRename={(id, text) => {
          setRenaming(null)
          if (text?.trim() && text.trim() !== design.layers.get(id)?.name) void run('layer.rename', { id, name: text.trim() })
        }}
        onContextMenu={(id, event) => {
          event.preventDefault()
          if (!selected.includes(id)) choose(view, design, [id])
          const box = event.currentTarget.getBoundingClientRect()
          setAsked('clientX' in event && event.clientX ? { x: event.clientX, y: event.clientY } : { x: box.left + 24, y: box.bottom })
        }}
        {...(readOnly
          ? {}
          : {
              pointerDrag: {
                keys: (key) => (selected.includes(key) ? selected : [key]),
                canDrop: (target, { keys }) => goal(keys, target.key, target.position) !== null,
                onDrop: (target, { keys }) => {
                  const place = goal(keys, target.key, target.position)
                  if (place) void run('layer.move', { ids: inOrder(keys), ...place })
                },
              },
              dropPositions: 'any' as const,
            })}
        empty={<p className="visual-note">{t('layers.empty')}</p>}
        rowHeight={28}
        testId="visual-layer-list"
      />
      {asked ? (
        <ContextMenu at={asked} onClose={() => setAsked(null)} label={t('panel.layers')} testId="visual-layer-menu">
          {menu()}
        </ContextMenu>
      ) : null}
    </Panel>
  )
}
