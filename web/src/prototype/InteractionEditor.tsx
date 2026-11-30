/**
 * The interaction editor popover (2.6, upstream `editor_popover`, `trigger_rows`,
 * `animation_rows`, `custom_easing_fields`, `curve`): floating left of the right panel, its top
 * at the interaction's row; the trigger, the actions (`ActionList`), and the animation with its
 * curve preview. Every edit runs `proto.interaction.set` (scrubs as one undo step).
 */
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { useDesignKit } from '../kit/hooks'
import { Button, IconButton, NumberField, Segmented, MenuButton, MenuSelect, useLayer } from '@kition/tessera/ui'
import { committed, fieldActions, fieldProps, Row, Separator, SubLabels, type FieldDrag, type MenuEntry, DROPDOWN, menuRows, useDropdownButton, dropdownTip, tipped } from '../ui'
import { ActionList } from './ActionList'
import type { ProtoAnswer, Tree } from './data'
import { CUSTOM_BEZIER, CUSTOM_SPRING, EASINGS, GAMEPAD_BUTTONS, TRANSITIONS, TRIGGERS, animates, easingEval, easingKind, easingLabel, easingSeconds, hasDirection, isSpring, keyCombo, transitionOf, triggerKind, triggerOf, walkActions, type Direction, type Easing, type Interaction, type TriggerLabel, type TransitionType, type Variables } from './model'
import { numberOf } from './PrototypePanel'
import { openEditor, setCapturing, useProtoState } from './store'
import { targetsFor } from './targets'
import { ChevronDownIcon, ChevronLeftIcon, ChevronRightIcon, ChevronUpIcon, XIcon, type IconComponent } from '@kition/tessera/icons/react'

export const EDITOR_WIDTH = 280

type Props = { node: number; index: number; interaction: Interaction; anchor: HTMLElement | null; proto: ProtoAnswer | null; tree: Tree | null; variables: Variables | null }

export type Patch = (fields: Record<string, unknown>) => void

export function InteractionEditor({ node, index, interaction, anchor, proto, tree, variables }: Props) {
  const { run, t } = useDesignKit()
  const box = useRef<HTMLDivElement>(null)
  const [at, setAt] = useState<{ left: number; top: number; maxHeight: number } | null>(null)
  const ids = targetsFor(proto, node)
  const patch: Patch = (fields) => void run('proto.interaction.set', { ids, index, ...fields })
  // On Tessera's layer stack, over what opened before it: Escape closes it while it is the topmost
  // layer that takes Escape, but not from one of its fields (the field's Escape cancels its edit);
  // its Delete is useEditorKeys'.
  const layer = useLayer(true, box, {
    onEscape: (event) => {
      const target = event.target
      if (target instanceof HTMLElement && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName))) return
      openEditor(null)
    },
  })

  // Top-right corner at (the panel's left − 8, the row's top), clamped to the window.
  useLayoutEffect(() => {
    const place = () => {
      const panel = document.querySelector('.design-right')?.getBoundingClientRect()
      const row = anchor?.getBoundingClientRect()
      if (!panel) return
      const y = row ? row.top : panel.top + 80
      const top = Math.max(48, Math.min(y, window.innerHeight - 420))
      // The body scrolls past the window's bottom − 64 (upstream `max_h`; the header is above it).
      setAt({ left: panel.left - 8 - EDITOR_WIDTH, top, maxHeight: Math.max(160, window.innerHeight - top - 64) })
    }
    place()
    window.addEventListener('resize', place)
    const scroller = anchor?.closest('.design-panel-scroll')
    scroller?.addEventListener('scroll', place)
    return () => {
      window.removeEventListener('resize', place)
      scroller?.removeEventListener('scroll', place)
    }
  }, [anchor])

  const animated = walkActions(interaction.actions).some(animates)
  return createPortal(
    <div ref={box} className="design-proto-editor design-layer" style={at ? { left: at.left, top: at.top } : { left: -9999, top: -9999 }} role="dialog" aria-label={t('Interaction')} data-testid="design-proto-editor" onKeyDown={layer.onKeyDown}>
      <div className="design-proto-editor-header">
        <span>{t('Interaction')}</span>
        <IconButton size="2xs" icon={XIcon} label={t('Close')} data-tip={t('Close')} iconSize={12} onClick={() => openEditor(null)} data-testid="design-proto-editor-close" tooltip="none" />
      </div>
      <Separator />
      <div className="design-proto-editor-body" style={{ maxHeight: at?.maxHeight }}>
        <TriggerRows interaction={interaction} patch={patch} node={node} index={index} />
        <Separator />
        <SubLabels labels={[interaction.actions.length > 1 ? t('Actions') : t('Action')]} />
        <ActionList node={node} index={index} ids={ids} actions={interaction.actions} prefix={[]} proto={proto} tree={tree} variables={variables} />
        {animated ? (
          <>
            <Separator />
            <AnimationRows interaction={interaction} patch={patch} ids={ids} index={index} />
          </>
        ) : null}
        <div style={{ height: 8 }} />
      </div>
    </div>,
    document.body,
  )
}

/** The trigger, its delay, and the key or controller button (`trigger_rows`). */
function TriggerRows({ interaction, patch, node, index }: { interaction: Interaction; patch: Patch; node: number; index: number }) {
  const { t } = useDesignKit()
  const trigger = interaction.trigger
  const capturing = useProtoState((s) => s.capturing)
  const options = TRIGGERS.flatMap((label, i) => [...(i === 4 || i === 5 || i === 9 ? [{ separator: true as const }] : []), { value: label, label: t(label) }])
  const delayField = (value: number, write: (v: number) => void) => (
    <Row>
      <span className="design-proto-row-label">{t('Delay')}</span>
      <NumberField {...fieldProps(value, { suffix: 'ms', precision: 0 })} label={t('Delay')} lead={false} width={96} step={10} min={0} max={600000} onChange={committed(write)} testId="design-proto-delay" />
    </Row>
  )
  // Key capture: the next key press (with held modifiers) is the trigger's key; Escape cancels unless the key is empty.
  // Listening from the same commit that shows "Press a key…" (a layout effect): a key pressed as soon as
  // it shows went to the canvas, and capture then took the next key instead (Enter in another field).
  useLayoutEffect(() => {
    if (!capturing || trigger.type !== 'keyPress') return undefined
    const key = (event: KeyboardEvent) => {
      const combo = keyCombo(event)
      if (!combo) return
      event.preventDefault()
      event.stopPropagation()
      setCapturing(false)
      if (event.key !== 'Escape' || !trigger.key) patch({ trigger: { type: 'keyPress', key: combo } })
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  }, [capturing, patch, trigger])
  // A new editor, or another trigger, stops recording.
  useEffect(() => () => setCapturing(false), [node, index])
  return (
    <>
      <SubLabels labels={[t('Trigger')]} />
      <Row>
        <MenuSelect<TriggerLabel>
          {...DROPDOWN}
          value={triggerKind(trigger)}
          width="100%"
          label={t('Trigger')}
          testId="design-proto-trigger"
          options={options}
          onChange={(label) => {
            const next = triggerOf(label, trigger)
            patch({ trigger: next })
            if (next.type === 'keyPress' && !next.key) setCapturing(true)
          }}
          data={dropdownTip(options, triggerKind(trigger))}
        />
      </Row>
      {trigger.type === 'mouseEnter' || trigger.type === 'mouseLeave' || trigger.type === 'mouseDown' || trigger.type === 'mouseUp' ? delayField(interaction.delay_ms ?? 0, (v) => patch({ delayMs: v })) : null}
      {trigger.type === 'afterDelay' ? delayField(trigger.ms, (v) => patch({ trigger: { type: 'afterDelay', ms: v } })) : null}
      {trigger.type === 'keyPress' ? (
        <Row>
          <Button size="2xs" className="design-proto-key" data-capturing={capturing || undefined} data-empty={!trigger.key || undefined} onClick={() => setCapturing(true)} data-testid="design-proto-key">
            {capturing ? t('Press a key…') : trigger.key || t('Click to record a key')}
          </Button>
          <MenuSelect
            {...DROPDOWN}
            value={null}
            placeholder={t('Controller')}
            width={92}
            menuWidth={160}
            label={t('Controller')}
            testId="design-proto-controller"
            options={GAMEPAD_BUTTONS.map((b) => ({ value: b, label: b, checked: trigger.key.toLowerCase() === b.toLowerCase() }))}
            onChange={(b) => {
              setCapturing(false)
              patch({ trigger: { type: 'keyPress', key: b } })
            }}
          />
        </Row>
      ) : null}
    </>
  )
}

const DIRECTIONS: Array<{ value: Direction; label: string; icon: IconComponent }> = [
  { value: 'left', label: 'Left', icon: ChevronLeftIcon },
  { value: 'right', label: 'Right', icon: ChevronRightIcon },
  { value: 'top', label: 'Up', icon: ChevronUpIcon },
  { value: 'bottom', label: 'Down', icon: ChevronDownIcon },
]

/** One undo step for a scrub of `proto.interaction.set` (upstream `begin_interaction("Edit")`). */
function useScrub(ids: number[], index: number, fields: (value: number) => Record<string, unknown>): FieldDrag {
  const { interaction } = useDesignKit()
  const live = useRef<ReturnType<typeof interaction> | null>(null)
  const latest = useRef(fields)
  latest.current = fields
  return {
    begin: () => {
      live.current = interaction('Edit')
    },
    move: (value) => live.current?.update('proto.interaction.set', { ids, index, ...latest.current(value) }),
    end: (cancelled) => {
      const now = live.current
      live.current = null
      void (cancelled ? now?.cancel() : now?.commit())
    },
  }
}

/** The transition, its direction, the easing and duration, custom curve fields and the curve preview (`animation_rows`). */
function AnimationRows({ interaction, patch, ids, index }: { interaction: Interaction; patch: Patch; ids: number[]; index: number }) {
  const { t } = useDesignKit()
  const { transition, easing } = interaction
  const duration = interaction.duration_ms
  const clampDuration = (v: number) => Math.round(Math.min(10000, Math.max(1, v)))
  const durationScrub = useScrub(ids, index, (v) => ({ durationMs: clampDuration(v) }))
  const transitionOptions = TRANSITIONS.flatMap(([value, label], i) => [...(i === 3 ? [{ separator: true as const }] : []), { value, label: t(label) }])
  const easingMenu = useDropdownButton({ label: t(easingLabel(easing)), width: 'calc(100% - 80px)', offset: 4, ariaLabel: t('Easing'), testId: 'design-proto-easing' })
  const easingItems = (): MenuEntry[] => {
    const all: Easing[] = [...EASINGS.map(([id]) => id), CUSTOM_BEZIER, CUSTOM_SPRING]
    return all.flatMap((e, i) => {
      const kind = easingKind(e)
      const row: MenuEntry = {
        label: t(easingLabel(e)),
        art: <CurveThumb easing={e} />,
        testId: `design-proto-easing-${kind}`,
        onSelect: () => patch({ easing: easingKind(easing) === kind ? easing : e }),
      }
      return i === 7 || i === EASINGS.length ? [{ type: 'separator' as const }, row] : [row]
    })
  }
  return (
    <>
      <SubLabels labels={[t('Animation')]} />
      <Row>
        <MenuSelect<TransitionType> {...DROPDOWN} value={transition.type} width="100%" label={t('Animation')} testId="design-proto-transition" options={transitionOptions} onChange={(type) => patch({ transition: transitionOf(type, transition) })} data={dropdownTip(transitionOptions, transition.type)} />
      </Row>
      {hasDirection(transition.type) ? (
        <Row>
          <Segmented size="2xs" tooltip="none" className="design-segmented"
            value={transition.direction ?? 'left'}
            cellWidth={32}
            label={t('Direction')}
            testId="design-proto-direction" groupTestId="design-proto-direction"
            segments={tipped(DIRECTIONS.map((d) => ({ value: d.value, label: t(d.label), icon: d.icon })))}
            onChange={(direction) => patch({ transition: { ...transition, direction } })}
          />
        </Row>
      ) : null}
      {transition.type !== 'instant' ? (
        <>
          <Row>
            <MenuButton {...easingMenu.props} minWidth={220}>{easingMenu.open ? menuRows(easingItems()) : null}</MenuButton>
            {isSpring(easing) ? (
              <span className="design-proto-spring-ms" data-tip={t('A spring plays until it settles: its mass, stiffness and damping set how long')} data-testid="design-proto-spring-ms">
                {`${Math.round(easingSeconds(easing, duration) * 1000)} ms`}
              </span>
            ) : (
              <NumberField {...fieldProps(duration, { suffix: 'ms', precision: 0 })} label={t('Duration')} lead={false} width={72} step={10} min={1} max={10000} {...fieldActions((edit) => patch({ durationMs: clampDuration(numberOf(edit, duration)) }), durationScrub)} testId="design-proto-duration" />
            )}
          </Row>
          <CustomEasingFields easing={easing} patch={patch} ids={ids} index={index} />
          <CurvePreview easing={easing} duration={duration} />
        </>
      ) : null}
    </>
  )
}

/** Fields for a custom bezier (X1, Y1, X2, Y2) or spring (mass, stiffness, damping) (`custom_easing_fields`). */
function CustomEasingFields({ easing, patch, ids, index }: { easing: Easing; patch: Patch; ids: number[]; index: number }) {
  const { t } = useDesignKit()
  const bezier = typeof easing === 'object' && 'customBezier' in easing ? easing.customBezier : null
  const springValues = typeof easing === 'object' && 'customSpring' in easing ? easing.customSpring : null
  const values = bezier ? [bezier.x1, bezier.y1, bezier.x2, bezier.y2] : springValues ? [springValues.mass, springValues.stiffness, springValues.damping] : []
  const make = (next: number[]): Easing =>
    bezier
      ? { customBezier: { x1: clamp(next[0]!, 0, 1), y1: clamp(next[1]!, -5, 5), x2: clamp(next[2]!, 0, 1), y2: clamp(next[3]!, -5, 5) } }
      : { customSpring: { mass: clamp(next[0]!, 0.01, 100), stiffness: clamp(next[1]!, 1, 10000), damping: clamp(next[2]!, 0, 1000) } }
  const scrubbers = [0, 1, 2, 3].map((i) =>
    // eslint-disable-next-line react-hooks/rules-of-hooks
    useScrub(ids, index, (v) => ({ easing: make(values.map((x, j) => (j === i ? v : x))) })),
  )
  if (!values.length) return null
  const names = bezier ? ['X1', 'Y1', 'X2', 'Y2'] : ['Mass', 'Stiffness', 'Damping']
  const steps = bezier ? [0.01, 0.01, 0.01, 0.01] : [0.1, 1, 0.5]
  return (
    <>
      <Row>
        <div className="design-proto-easing-fields" data-count={values.length}>
          {values.map((value, i) => (
            <NumberField
              key={names[i]}
              {...fieldProps(Math.round(value * 100) / 100)}
              label={bezier ? names[i]! : t(names[i]!)}
              name={t(names[i]!)}
              lead={Boolean(bezier)}
              step={steps[i]}
              width="100%"
              {...fieldActions((edit) => patch({ easing: make(values.map((x, j) => (j === i ? numberOf(edit, x) : x))) }), scrubbers[i])}
              testId={`design-proto-easing-field-${i}`}
            />
          ))}
        </div>
      </Row>
      {springValues ? <SubLabels labels={[t('Mass · Stiffness · Damping')]} /> : null}
    </>
  )
}

const clamp = (v: number, lo: number, hi: number) => (Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : lo)

/** The curve as an SVG path in a `w` × `h` box (x = time, y = progress up). */
function curvePath(easing: Easing, w: number, h: number) {
  const n = 48
  const points: string[] = []
  for (let i = 0; i <= n; i += 1) {
    const x = i / n
    points.push(`${(w * x).toFixed(2)},${(h - h * easingEval(easing, x)).toFixed(2)}`)
  }
  return `M${points.join('L')}`
}

/** The easing menu's 28 × 18 curve thumbnail. */
function CurveThumb({ easing }: { easing: Easing }) {
  return (
    <svg className="design-proto-curve-thumb" width="28" height="18" viewBox="0 0 28 18" overflow="visible" aria-hidden="true">
      <path d={curvePath(easing, 28, 18)} fill="none" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  )
}

/** How long the dot rests at the end each time round (s), and how often it plays when shown or changed. */
const CURVE_HOLD = 0.6
const CURVE_PLAYS = 2

/** The curve preview (72 tall): a dot runs along the curve twice when shown or changed, and loops while hovered. */
function CurvePreview({ easing, duration }: { easing: Easing; duration: number }) {
  const box = useRef<HTMLDivElement>(null)
  const [size, setSize] = useState({ w: 216, h: 40 })
  const [phase, setPhase] = useState(1)
  const [hovered, setHovered] = useState(false)
  const key = `${JSON.stringify(easing)}:${duration}`
  useLayoutEffect(() => {
    const el = box.current
    if (el) setSize({ w: el.clientWidth - 20, h: el.clientHeight - 24 })
  }, [])
  useEffect(() => {
    const reduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
    if (reduce) {
      setPhase(1)
      return undefined
    }
    const period = Math.max(0.05, easingSeconds(easing, duration)) + CURVE_HOLD
    const start = performance.now()
    let frame = 0
    const tick = (now: number) => {
      const elapsed = (now - start) / 1000
      if (!hovered && elapsed >= period * CURVE_PLAYS) {
        setPhase(1)
        return
      }
      setPhase(Math.min(1, (elapsed % period) / (period - CURVE_HOLD)))
      frame = requestAnimationFrame(tick)
    }
    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, hovered])
  const { w, h } = size
  const x = w * phase
  const y = h - h * easingEval(easing, phase)
  return (
    <div className="design-proto-curve-row">
      <div ref={box} className="design-proto-curve" onPointerEnter={() => setHovered(true)} onPointerLeave={() => setHovered(false)} data-testid="design-proto-curve">
        <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} overflow="visible" aria-hidden="true">
          <path d={curvePath(easing, w, h)} fill="none" stroke="var(--design-accent-line)" strokeWidth="1.5" />
          <circle cx={x} cy={y} r="3" fill="var(--design-accent-line)" />
        </svg>
      </div>
    </div>
  )
}
