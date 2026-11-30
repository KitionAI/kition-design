/**
 * The editor's menus are Tessera's `ContextMenu` (opened beside an element with `anchor`, drawn at
 * the end of the page with `portal`, the keyboard back to the editor with `returnFocus={menuReturn}`)
 * and its rows Tessera's `MenuItem`s, `SubMenu`s and `MenuSeparator`s. The panels describe their
 * menus as lists of `MenuEntry`; `menuRows` draws such a list as Tessera's rows.
 */
import { Fragment, type ReactNode } from 'react'
import { MenuItem, MenuSeparator, SubMenu } from '@kition/tessera/ui'
import type { IconComponent } from '@kition/tessera/icons/react'

/** A row that runs something. */
export type MenuChoice = {
  type?: 'item'
  label: string
  /** Shown at the row's end, already in display form (`prettyShortcut`). */
  shortcut?: string
  /** A toggle: a check mark while on (in the icon's place). */
  checked?: boolean
  disabled?: boolean
  icon?: IconComponent
  /** Extra inset of the row's start (Select layer ▸ indents 12 px per depth). */
  indent?: number
  onSelect: () => void
  testId?: string
  /** A small drawing at the row's end, before the shortcut (stroke caps, width profiles, a swatch). */
  art?: ReactNode
  /** The pointer or the arrow keys are on the row (a live preview). */
  onHover?: () => void
}

export type MenuEntry =
  | MenuChoice
  | { type: 'separator' }
  /** A row that opens its own menu beside it; its flyout's test id is `${testId}-menu`. */
  | { type: 'submenu'; label: string; items: MenuEntry[]; disabled?: boolean; testId?: string }
  /** Any content (a heading, a note, a grid of buttons). */
  | { type: 'custom'; render: () => ReactNode }

/** Tessera's rows for `entries`. */
export function menuRows(entries: MenuEntry[]): ReactNode[] {
  return entries.map((entry, index) => {
    switch (entry.type) {
      case 'separator':
        return <MenuSeparator key={index} />
      case 'custom':
        return <Fragment key={index}>{entry.render()}</Fragment>
      case 'submenu':
        return (
          <SubMenu key={index} label={entry.label} disabled={entry.disabled} testId={entry.testId}>
            {menuRows(entry.items)}
          </SubMenu>
        )
      default:
        return (
          <MenuItem
            key={index}
            label={entry.label}
            icon={entry.icon}
            shortcut={entry.shortcut}
            checked={entry.checked}
            disabled={entry.disabled}
            art={entry.art}
            onHover={entry.onHover}
            style={entry.indent ? { paddingLeft: 8 + entry.indent } : undefined}
            onSelect={entry.onSelect}
            testId={entry.testId}
          />
        )
    }
  })
}
