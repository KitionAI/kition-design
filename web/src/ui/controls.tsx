/**
 * The inspector's own parts (2.1 §7): the section header, rows, sublabels, separators and notes.
 * Buttons, icon buttons, check boxes, radios and segmented groups are Tessera's
 * (`@kition/tessera/ui`).
 */
import type { CSSProperties, MouseEvent, ReactNode } from 'react'
import { IconButton, type Segment } from '@kition/tessera/ui'
import type { IconComponent } from '@kition/tessera/icons/react'

/** A header's icon action: `label` names it, `tip` is its tooltip when it adds a shortcut ("Show/Hide  ⇧⌘H"). */
export type HeaderAction = { icon: IconComponent; label: string; tip?: string; onClick: () => void; pressed?: boolean; testId?: string }

/**
 * The section header (`section_header`): 40 tall, the title `semibold(11)` at +16, 24 × 24 action
 * buttons from the right. A `dim` (empty) section's title is `text_secondary` and a click anywhere
 * on it runs its first action (its "+").
 */
export function SectionHeader({ title, actions = [], dim = false, dimAction = 0, onContextMenu, testId, children }: { title: ReactNode; actions?: HeaderAction[]; dim?: boolean; /** The action a dim header's click runs (its "+"; the first by default). */ dimAction?: number; onContextMenu?: (event: MouseEvent<HTMLDivElement>) => void; testId?: string; children?: ReactNode }) {
  const add = dim ? actions[dimAction] : undefined
  return (
    <div className="design-section-header" data-dim={dim || undefined} onClick={add ? () => add.onClick() : undefined} onContextMenu={onContextMenu} data-testid={testId}>
      <span className="design-section-header-title">{title}</span>
      {children}
      <span className="design-section-header-actions" onClick={(event) => event.stopPropagation()}>
        {actions.map((action) => (
          <IconButton key={action.label} size="2xs" icon={action.icon} label={action.label} data-tip={action.tip ?? action.label} tooltip="none" pressed={action.pressed} onClick={action.onClick} data-testid={action.testId} />
        ))}
      </span>
    </div>
  )
}

/** A property row: full width × `height` (32), content inset 16, items 8 apart. */
export function Row({ children, height = 32, style, testId }: { children: ReactNode; height?: number; style?: CSSProperties; testId?: string }) {
  return (
    <div className="design-row" style={{ minHeight: height, ...style }} data-testid={testId}>
      {children}
    </div>
  )
}

/**
 * Sublabels above a row of two fields (`sublabels`): 18 tall, `regular(10)` `text_secondary`; the
 * second starts at the second column (`col` + 8).
 */
export function SubLabels({ labels, column }: { labels: string[]; column?: number }) {
  return (
    <div className="design-sublabels">
      {labels.map((label, index) => (
        <span key={index} style={index === 0 && column ? { width: column, flex: 'none' } : undefined} data-tip={label.length > 14 ? label : undefined}>
          {label}
        </span>
      ))}
    </div>
  )
}

export function Separator() {
  return <hr className="design-separator" />
}

/** A wrapped note (`note`): padding 16 × 6, `regular(11)`. */
export function Note({ children }: { children: ReactNode }) {
  return <div className="design-note">{children}</div>
}

/** The two-column field width at panel width `w` (`col_width`): 84 at 240. */
export function columnWidth(w: number) {
  return Math.max((w - 32 - 8 - 32) / 2, 40)
}

/**
 * A `Segmented`'s cells (drawn with `tooltip="none"`) with the editor's tooltip on each icon cell:
 * its label as `data-tip`, through the cell's `data`.
 */
export function tipped<V extends string>(segments: readonly Segment<V>[]): Segment<V>[] {
  return segments.map((segment) => (segment.icon ? { ...segment, data: { ...segment.data, tip: segment.label } } : segment))
}
