/** The fields of the panel of properties, for one layer and for several that differ. */
import type { ReactNode } from 'react'
import { NumberField, Switch } from '@kition/base/editor'
import { MenuSelect } from '@kition/tessera/ui'
import type { Detail } from '../design/details'

/** What all of them have alike; `undefined` when they differ, or have none. */
export function alike<R>(details: readonly Detail[], of: (detail: Detail) => R): R | undefined {
  const [first, ...others] = details.map(of)
  const told = JSON.stringify(first)
  return others.every((one) => JSON.stringify(one) === told) ? first : undefined
}
export const differ = (details: readonly Detail[], of: (detail: Detail) => unknown): boolean => new Set(details.map((one) => JSON.stringify(of(one)))).size > 1

type NumberOf = {
  label: string
  details: readonly Detail[]
  of: (detail: Detail) => number | undefined
  /** The value, `final` once it is let go of. */
  onSet: (value: number, final: boolean) => void
  testId: string
  min?: number
  max?: number
  step?: number
  precision?: number
  unit?: string
  disabled?: boolean
}

export function NumberOf({ details, of, onSet, precision = 2, ...field }: NumberOf) {
  const mixed = differ(details, of)
  return <NumberField {...field} precision={precision} value={mixed ? null : (alike(details, of) ?? null)} mixed={mixed} onChange={(value, final) => onSet(value, final)} />
}

export function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="design-row">
      <span className="design-label">{label}</span>
      {children}
    </div>
  )
}

export function Choose<V extends string>({ label, value, choices, mixed = false, disabled = false, onChange, testId }: { label: string; value: V | null; choices: readonly (readonly [V, string])[]; mixed?: boolean; disabled?: boolean; onChange: (value: V) => void; testId: string }) {
  return (
    <Row label={label}>
      <MenuSelect label={label} value={value} mixed={mixed} disabled={disabled} options={choices.map(([choice, name]) => ({ value: choice, label: name }))} onChange={onChange} size="sm" width="100%" maxHeight={320} testId={testId} />
    </Row>
  )
}

export function Toggle({ label, on, onChange, testId }: { label: string; on: boolean; onChange: (on: boolean) => void; testId: string }) {
  return (
    <Row label={label}>
      <Switch aria-label={label} checked={on} onCheckedChange={onChange} data-testid={testId} />
    </Row>
  )
}
