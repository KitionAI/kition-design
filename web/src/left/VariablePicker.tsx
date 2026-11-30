/**
 * The variable picker (2.2, `variable_ui.rs` `picker`): the popover listing the variables
 * that fit, by collection, with a search, as the engine filters them (`query('variables.pickFor')`:
 * the type, the field's scope on every layer, a style field's scopes, no alias loops). Picking
 * binds a layer field, makes a value an alias, binds a style field, or hands the variable to whoever
 * asked. Enabled libraries' variables follow under "{library} · {collection}" (to bind or alias):
 * picking one copies it in (`library.bindVariable`, `library.aliasVariable`). Open it with
 * `openVariablePicker` (the `variablePicker.open` UI request).
 */
import { useLayoutEffect, useRef, useState } from 'react'
import { useDesignKit, useQuery } from '../kit/hooks'
import { dispatchUiRequests } from '../kit/requests'
import { VariableIcon } from '@kition/tessera/icons/react'
import { colorCss } from './swatch'
import { display, resolve, useVariables, type Variable, type VariableKind, type Variables } from './variables'
import { ListBox, TextInput, useLayer } from '@kition/tessera/ui'
import { useKeyboardReturn } from '../kit/focus'

export type VariablePickTarget =
  | { bind: { ids: number[]; field: string } }
  | { alias: { variable: string; mode: string } }
  | { style: { style: string; field: string } }
  /** Anyone else (a prototype action): gets the variable's id. */
  | { pick: (id: string) => void }

export type VariablePickerRequest = {
  target: VariablePickTarget
  /** The type that fits (null: any; an alias takes its variable's type). */
  kind?: VariableKind | null
  /** Where it opens (window px): its top-left, 4 px lower. */
  x: number
  y: number
}

/** Opens the variable picker. */
export function openVariablePicker(request: VariablePickerRequest) {
  dispatchUiRequests([{ kind: 'variablePicker.open', data: request }])
}

const NONE: Record<string, [string, string]> = {
  color: ['No colour variables fit here.', 'No colour variables yet. Create them in Local variables.'],
  number: ['No number variables fit here.', 'No number variables yet. Create them in Local variables.'],
  string: ['No string variables fit here.', 'No string variables yet. Create them in Local variables.'],
  boolean: ['No boolean variables fit here.', 'No boolean variables yet. Create them in Local variables.'],
  any: ['No variables fit here.', 'No variables yet. Create them in Local variables.'],
}

/** One variable of `variables.pickFor` (bindings/wasm/src/lists.rs `pick_for`). */
type Pickable = { id: string; name: string; kind: VariableKind; swatch: string | null; display: string }
type PickFor = { scope: string | string[] | null; groups: Array<{ collection: string; name: string; library: null | { id: string; name: string }; variables: Pickable[] }> }

/** `variables.pickFor`'s params for a picker request. */
function pickParams(target: VariablePickTarget, kind: VariableKind | null | undefined, query: string): Record<string, unknown> {
  const base: Record<string, unknown> = { ...(kind ? { kind } : {}), ...(query ? { query } : {}) }
  if ('bind' in target) return { ...base, target: 'bind', ids: target.bind.ids, field: target.bind.field }
  if ('alias' in target) return { ...base, target: 'alias', variable: target.alias.variable }
  if ('style' in target) return { ...base, target: 'style', style: target.style.style, field: target.style.field }
  return { ...base, target: 'proto' }
}

/** A collection's variables in a `VariableList`: its heading and its rows. */
export type VariableGroup = {
  key: string
  label: string
  testId?: string
  data?: Record<string, string | undefined>
  rows: Array<{ key: string; name: string; swatch: string | null; value?: string; testId?: string }>
}

/**
 * The pickers' variables (`picker` rows): Tessera's ListBox under the collections' headings, each
 * row the swatch (colours) or the variable icon, the name and other types' value. A click picks
 * (Enter or Space too); the arrows only move.
 */
export function VariableList({ label, groups, onPick }: { label: string; groups: VariableGroup[]; onPick: (key: string) => void }) {
  return (
    <ListBox
      label={label}
      className="design-var-list"
      selectionFollowsFocus={false}
      selected={[]}
      onSelect={(_keys, { key }) => key && onPick(key)}
      groups={groups.map((group) => ({ key: group.key, label: group.label, className: 'design-var-group', testId: group.testId, data: group.data }))}
      rows={groups.flatMap((group) =>
        group.rows.map((row) => ({
          key: row.key,
          label: row.name,
          group: group.key,
          lead: row.swatch ? <span className="design-left-swatch" style={{ background: row.swatch }} /> : <VariableIcon size={12} />,
          trailing: row.value ? <span className="design-var-row-value">{row.value}</span> : undefined,
          className: 'design-var-row',
          testId: row.testId,
        })),
      )}
    />
  )
}

/** A variable's row in a `VariableList`: its colour or its value, as `resolve` reads it in `vars`. */
export function variableRow(vars: Variables, variable: Variable, t: (key: string) => string, testId?: string): VariableGroup['rows'][number] {
  const value = resolve(vars, variable.id)
  return { key: variable.id, name: variable.name, swatch: value?.type === 'color' ? colorCss(value.value) : null, value: value && value.type !== 'color' ? display(value, t) : undefined, testId }
}

export function VariablePicker({ request, onClose }: { request: VariablePickerRequest; onClose: () => void }) {
  // Closed, the keyboard is the editor's again (its search had it).
  useKeyboardReturn()
  const { t, run } = useDesignKit()
  const vars = useVariables()
  const [query, setQuery] = useState('')
  const panel = useRef<HTMLDivElement>(null)
  const [at, setAt] = useState({ left: request.x, top: request.y + 4 })
  useLayoutEffect(() => {
    const el = panel.current
    if (!el) return
    const left = Math.max(8, Math.min(request.x, window.innerWidth - el.offsetWidth - 8))
    const top = Math.max(8, Math.min(request.y + 4, window.innerHeight - el.offsetHeight - 8))
    setAt((now) => (now.left === left && now.top === top ? now : { left, top }))
  })
  // On Tessera's layer stack: a press outside it (and outside the layers opened over it) closes it,
  // and so does Escape while it is the topmost layer, before the canvas hears the key.
  const layer = useLayer(true, panel, { onPressOutside: () => onClose(), onEscape: () => onClose() })

  const target = request.target
  const q = query.trim()
  const answer = useQuery<PickFor>('variables.pickFor', pickParams(target, request.kind, q))
  // The last list stays while the next search's answer is on its way.
  const last = useRef<PickFor | null>(null)
  if (answer) last.current = answer
  const groups = (answer ?? last.current)?.groups ?? []

  const pick = (id: string, library: string | null) => {
    onClose()
    if (library && 'bind' in target) void run('library.bindVariable', { library, variable: id, ids: target.bind.ids, field: target.bind.field })
    else if (library && 'alias' in target) void run('library.aliasVariable', { library, alias: id, variable: target.alias.variable, mode: target.alias.mode })
    else if (library) return
    else if ('bind' in target) void run('variable.bind', { ids: target.bind.ids, field: target.bind.field, variable: id })
    else if ('alias' in target) void run('variable.set', { variable: target.alias.variable, mode: target.alias.mode, value: { alias: id } })
    else if ('style' in target) void run('style.bind', { style: target.style.style, field: target.style.field, variable: id })
    else target.pick(id)
  }
  const none = NONE[request.kind ?? 'any'] ?? NONE.any
  const anyOfKind = vars.variables.some((v) => request.kind == null || v.resolvedType === request.kind)
  const loaded = answer != null || last.current != null

  return (
    <div ref={panel} className="design-dark-popover design-var-picker design-layer" style={at} role="dialog" aria-label={t('Variables')} data-testid="design-variable-picker" onKeyDown={layer.onKeyDown}>
      <div className="design-dark-popover-title">{t('Variables')}</div>
      <TextInput size="2xs" className="design-dark-search" value={query} placeholder={t('Search')} aria-label={t('Search')} autoFocus spellCheck={false} onChange={(event) => setQuery(event.target.value)} data-testid="design-variable-picker-search" />
      <div className="design-dark-popover-scroll" style={{ maxHeight: 280 }}>
        <VariableList
          label={t('Variables')}
          groups={groups.map((group) => ({
            key: `${group.library?.id ?? ''}/${group.collection}`,
            label: group.library ? `${group.library.name} · ${group.name}` : group.name,
            testId: `design-variable-picker-group-${group.collection}`,
            data: { library: group.library?.id },
            rows: group.variables.map((v) => ({
              key: `${group.library?.id ?? ''}|${v.id}`,
              name: v.name,
              swatch: v.swatch,
              value: v.display ? (v.kind === 'boolean' ? t(v.display === 'true' ? 'True' : v.display === 'false' ? 'False' : v.display) : v.display) : undefined,
              testId: `design-variable-pick-${v.id}`,
            })),
          }))}
          onPick={(key) => {
            const at = key.indexOf('|')
            pick(key.slice(at + 1), key.slice(0, at) || null)
          }}
        />
      </div>
      {loaded && groups.length === 0 ? <div className="design-dark-caption" style={{ fontSize: 11 }}>{t(anyOfKind ? none[0] : none[1])}</div> : null}
    </div>
  )
}
