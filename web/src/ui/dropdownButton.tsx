/**
 * A dropdown-looking button whose menu runs actions (`dropdown(...)` upstream with
 * `menu_item_with` rows): Tessera's `MenuButton`, its trigger Tessera's `Button` in the panels'
 * dropdown look (`design-dropdown`), its menu drawn at the end of the page right under the button
 * and at least as wide as it, the keyboard back to the editor as it closes (`menuReturn`; with
 * `escapeToButton`, Escape gives it to the button).
 *
 * The panels' dropdowns that choose a value are Tessera's `MenuSelect` (`DROPDOWN`). This is for the
 * menus whose rows run an action rather than pick a value (letters on a closed `MenuSelect` pick a
 * choice, which must not run "Remove min and max"), preview the row under the pointer, carry art at
 * their end (stroke caps, width profiles, easing curves), headings, or a check list of several.
 *
 * `const menu = useDropdownButton({ label, … })` and then
 * `<MenuButton {...menu.props}>{menuRows(items)}</MenuButton>`; `menu.button` is the button.
 */
import { useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { ChevronDownIcon, type IconComponent } from '@kition/tessera/icons/react'
import { Button, type MenuButtonProps } from '@kition/tessera/ui'
import { menuReturn, menuReturnEscapeTo } from '../kit/focus'

export type DropdownLook = {
  /** What the button shows. */
  label: string
  width?: CSSProperties['width']
  /** A lead icon before the label. */
  icon?: IconComponent
  /** Any lead drawing before the label (a frame or variable glyph of its own size). */
  lead?: ReactNode
  /** A drawing at the button's end, before the chevron (the current width profile, brush). */
  art?: ReactNode
  /** Several values: the label is drawn greyed. */
  mixed?: boolean
  disabled?: boolean
  /** The gap between the button and the menu (0: right under it). */
  offset?: number
  /** The button's and the menu's accessible name, when the label does not say what it is. */
  ariaLabel?: string
  /** The editor's tooltip (`data-tip`). */
  tip?: string
  /** The menu opened or closed (closed: end a row's live preview). */
  onOpenChange?: (open: boolean) => void
  /** Escape gives the keyboard back to the button (a pick still gives it to the editor). */
  escapeToButton?: boolean
  /** The button's test id; the menu's is `${testId}-menu`. */
  testId?: string
}

/**
 * The props of a `MenuButton` drawn as the panels' dropdown, its menu at least as wide as the button
 * (`matchWidth`; a `minWidth` given beside it wins when wider). The panel holds it open (`open`):
 * a few panels draw their rows only while it is.
 */
export function useDropdownButton({ label, width, icon: Glyph, lead, art, mixed, disabled, offset = 0, ariaLabel, tip, onOpenChange, escapeToButton, testId }: DropdownLook) {
  const button = useRef<HTMLButtonElement>(null)
  const [open, setOpen] = useState(false)
  const [toButton] = useState(() => menuReturnEscapeTo(() => button.current))
  const props: Omit<MenuButtonProps, 'children'> = {
    open,
    onOpenChange: (next) => {
      setOpen(next)
      onOpenChange?.(next)
    },
    portal: true,
    offset,
    matchWidth: true,
    returnFocus: escapeToButton ? toButton : menuReturn,
    label: ariaLabel ?? label,
    menuTestId: testId ? `${testId}-menu` : undefined,
    trigger: ({ open: shown, toggle }) => (
      <Button
        ref={button}
        size="2xs"
        className="design-dropdown"
        style={{ width }}
        disabled={disabled}
        aria-haspopup="menu"
        aria-expanded={shown}
        aria-label={ariaLabel}
        data-tip={tip}
        data-mixed={mixed || undefined}
        data-testid={testId}
        onClick={toggle}
      >
        {Glyph || lead ? <span className="design-dropdown-lead">{Glyph ? <Glyph size={14} /> : lead}</span> : null}
        <span className="design-dropdown-label">{label}</span>
        {art ? <span className="design-dropdown-art">{art}</span> : null}
        <ChevronDownIcon size={12} className="design-chevron" />
      </Button>
    ),
  }
  return { button, open, props }
}
