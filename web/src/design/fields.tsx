/**
 * The Design panel's field building blocks: sublabels on the panel's two columns, bindable number
 * fields (`variable_ui::number_field*`: the variable button while hovered, the bound chip with its
 * detach button), the add-limit slot, and the full-width "wide" row.
 */
import { useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { useDesignKit, useQuery } from '../kit/hooks'
import { ChevronDownIcon, PlusIcon, VariableIcon, type IconComponent } from '@kition/tessera/icons/react'
import { Button, ContextMenu, IconButton, NumberField, type NumberFieldProps } from '@kition/tessera/ui'
import { dispatchUiRequests } from '../kit/requests'
import { menuRows, type MenuEntry } from '../ui'
import { common, type NodeJson } from './model'
import { menuReturn } from '../kit/focus'

/** The width of one field column (`col_width`), from the panel's width. */
export const COL = 'var(--design-col)'
/** Both columns and the gap between them (`col * 2 + 8`). */
export const COL2 = 'calc(var(--design-col) * 2 + 8px)'

/** Sublabels over the two columns (`sublabels`). */
export function Sub({ a, b }: { a: string; b?: string | null }) {
  return (
    <div className="design-sublabels">
      <span style={b ? { width: COL, flex: 'none' } : undefined} data-tip={a.length > 14 ? a : undefined}>
        {a}
      </span>
      {b ? <span data-tip={b.length > 14 ? b : undefined}>{b}</span> : null}
    </div>
  )
}

/** A panel row (`row(h)`): content inset 16, items 8 apart, centred. */
export function Line({ children, h = 32, style, testId }: { children: ReactNode; h?: number; style?: CSSProperties; testId?: string }) {
  return (
    <div className="design-row design-d-row" style={{ height: h, minHeight: h, ...style }} data-testid={testId}>
      {children}
    </div>
  )
}

export function Space({ h = 8 }: { h?: number }) {
  return <div style={{ height: h }} />
}

type Variable = { id: string; name: string; resolvedType: string }

/** The local variables (`query('variables')`). */
export function useVariables(): Variable[] {
  return useQuery<{ variables: Variable[] }>('variables')?.variables ?? []
}

export type BindableProps = Omit<NumberFieldProps, 'addon' | 'bound'> & {
  ids: readonly number[]
  nodes: readonly NodeJson[]
  /** The bound-variable key (`width`, `opacity`, `paddingLeft`, `layoutGrids/0/size`). */
  field: string
  /** The variable type the field takes. */
  kind?: 'number' | 'boolean' | 'string' | 'color'
}

/**
 * A number field that can be bound to a variable (Tessera's `NumberField`, `addon` and `bound`):
 * while hovered an `Apply variable` button opens the matching variables; bound, the field is a
 * chip with the variable's name and a detach button.
 */
export function BindableField({ ids, nodes, field, kind = 'number', ...props }: BindableProps) {
  const { run, t } = useDesignKit()
  const variables = useVariables()
  const bound = common(nodes, (n) => n.boundVariables?.[field] ?? null)
  const name = bound ? (variables.find((v) => v.id === bound)?.name ?? bound) : null
  const pick = (event: { currentTarget: Element }) => openVariables(ids, field, kind, event.currentTarget)
  return (
    <NumberField
      {...props}
      addon={
        // Out of the Tab order: Tab in W goes on to H, not to this button shown while hovered.
        <IconButton size="4xs" icon={VariableIcon} tabIndex={-1} tooltip="none" label={t('Apply variable')} data-tip={t('Apply variable')} onClick={pick} />
      }
      bound={
        bound && name
          ? { label: name.split('/').pop() ?? name, title: name, onClick: pick, onDetach: () => void run('variable.bind', { ids, field, variable: null }), detachLabel: t('Detach variable'), data: { tip: name }, detachData: { tip: t('Detach variable') } }
          : undefined
      }
    />
  )
}

/**
 * Opens the variable picker (the left panel package's, UI request `variablePicker.open`) under
 * `anchor`, binding field `field` of layers `ids` to a variable of `kind`.
 */
export function openVariables(ids: readonly number[], field: string, kind: string, anchor: Element) {
  const rect = anchor.closest('.kui-number-field')?.getBoundingClientRect() ?? anchor.getBoundingClientRect()
  dispatchUiRequests([{ kind: 'variablePicker.open', data: { target: { bind: { ids: [...ids], field } }, kind, x: rect.left, y: rect.bottom } }])
}

/** A quiet button the size of a field ("+ Max W"), offering to add what is missing. */
export function AddSlot({ label, tip, onClick, testId }: { label: string; tip: string; onClick: () => void; testId?: string }) {
  return (
    <Button size="2xs" variant="ghost" className="design-d-add-slot" style={{ width: COL }} data-tip={tip} aria-label={tip} onClick={onClick} data-testid={testId}>
      <PlusIcon size={10} />
      <span>{label}</span>
    </Button>
  )
}

/** A full-width outlined button in a 40 tall row (`wide_button`). */
export function WideButton({ label, onClick, testId, disabled }: { label: string; onClick: () => void; testId?: string; disabled?: boolean }) {
  return (
    <div className="design-row" style={{ height: 40 }}>
      <Button size="2xs" style={{ width: '100%' }} onClick={onClick} data-testid={testId} disabled={disabled}>
        {label}
      </Button>
    </div>
  )
}

/**
 * A dropdown-looking button that runs an action (`dropdown(...).clicked()`): Combine as variants,
 * Add variant, Open variables. Tessera's Button in the panels' dropdown look.
 */
export function ActionField({ label, icon: Glyph, width, onClick, testId }: { label: string; icon?: IconComponent; width: CSSProperties['width']; onClick: () => void; testId?: string }) {
  return (
    <Button size="2xs" className="design-dropdown" style={{ width }} onClick={onClick} data-testid={testId}>
      {Glyph ? (
        <span className="design-dropdown-lead">
          <Glyph size={14} />
        </span>
      ) : null}
      <span className="design-dropdown-label">{label}</span>
      <ChevronDownIcon size={12} className="design-chevron" />
    </Button>
  )
}

/** A light menu opened from an anchor element, while `open`. */
export function useMenu() {
  const anchor = useRef<HTMLElement | null>(null)
  const [open, setOpen] = useState(false)
  return {
    ref: (el: HTMLElement | null) => {
      anchor.current = el
    },
    open,
    toggle: () => setOpen((now) => !now),
    show: (items: MenuEntry[], minWidth?: number, testId?: string, maxHeight?: number) =>
      open ? <ContextMenu anchor={anchor.current} offset={0} minWidth={minWidth ?? anchor.current?.offsetWidth} maxHeight={maxHeight} portal returnFocus={menuReturn} onClose={() => setOpen(false)} testId={testId}>{menuRows(items)}</ContextMenu> : null,
  }
}

/** A heading row inside a light menu (frame preset categories, component pages). */
export function menuHeading(text: string): MenuEntry {
  return { type: 'custom', render: () => <div className="design-d-menu-heading">{text}</div> }
}
