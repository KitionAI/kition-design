/**
 * The editor's dropdowns are Tessera's `MenuSelect`. `DROPDOWN` is how they all sit in the panels
 * (spread it on each): 24 px (`2xs`), the menu right under the button, the field-coloured look of
 * the panels (`design-dropdown`, app.css), and the keyboard back to the editor once a choice is
 * made (`menuReturn`), as the panels' other controls do.
 */
import type { MenuSelectOption } from '@kition/tessera/ui'
import { menuReturn } from '../kit/focus'

export const DROPDOWN = { size: '2xs', offset: 0, className: 'design-dropdown', returnFocus: menuReturn } as const

/** The button's tooltip (`data-tip`, through `MenuSelect`'s `data`): the current choice's text when it is too long to show whole. */
export function dropdownTip<V extends string>(options: readonly MenuSelectOption<V>[], value: V | null): { tip?: string } {
  const current = options.find((option) => !('separator' in option) && option.value === value)
  const label = current && !('separator' in current) ? current.label : undefined
  return { tip: label && label.length > 18 ? label : undefined }
}
