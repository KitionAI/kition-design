/**
 * The dialogs are Tessera's `Dialog` (modeless, the canvas keeps its keys, the newest takes Escape
 * after any menu or popover above it), in the editor's dialog window look (`design-dialog`,
 * menus.css): a 56 px title band with the centred title and its close X, a 20 px padded body, the
 * buttons left-aligned. `Caption` is their text.
 */
import type { CSSProperties, ReactNode } from 'react'
import '../menus/menus.css'
import './dialogs.css'

/** A caption (`widgets::label`, regular 11), `secondary`, `danger` or `success` coloured. */
export function Caption({ children, tone, style }: { children: ReactNode; tone?: 'secondary' | 'danger' | 'success' | 'tertiary'; style?: CSSProperties }) {
  return (
    <div className="design-dialog-caption" data-tone={tone} style={style}>
      {children}
    </div>
  )
}
