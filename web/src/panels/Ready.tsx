/** Designs to begin with, by kind; for a logo the person's own name is in all of them at once. */
import { useEffect, useMemo, useState } from 'react'
import { Button, TextInput } from '@kition/base/editor'
import type { Plan } from '../make/plan'
import { arrangementOf, KINDS, type Kind } from '../make/kinds'
import { boundColors, keeping, sizedFor } from '../make/place'
import { ready } from '../make/ready'
import { variations } from '../make/vary'
import { useDesign, useView } from '../openDesign'
import { activePage } from '../view/add'
import { DraftCard } from './DraftCard'

/** A value once the hand rests. */
function useRested(value: string): string {
  const [rested, setRested] = useState(value)
  useEffect(() => {
    const timer = window.setTimeout(() => setRested(value), 350)
    return () => window.clearTimeout(timer)
  }, [value])
  return rested
}

const LOGOS = 12

export function LogoMaker({ onPick, fresh }: { onPick: (plan: Plan) => void; fresh: boolean }) {
  const openDesign = useDesign()
  const { design, language, t } = openDesign
  const [name, setName] = useState('')
  const [line, setLine] = useState('')
  const [about, setAbout] = useState('')
  const [count, setCount] = useState(LOGOS)
  const [title, subtitle, does] = [useRested(name).trim(), useRested(line).trim(), useRested(about).trim()]
  const page = useView((now) => now.page)
  const bound = useMemo(() => (fresh ? null : boundColors(openDesign, activePage(openDesign) ?? null)), [design, fresh, page])
  const plans = useMemo(() => {
    const samples = ready(language).filter(({ kind }) => kind === 'logo')
    const mine = title ? variations({ kind: 'logo', words: { title, ...(subtitle ? { subtitle } : {}) }, about: does }, 0, count) : samples
    return mine.map((plan) => keeping(plan, bound))
  }, [bound, count, does, language, subtitle, title])
  return (
    <>
      <div className="design-logo-words">
        <label>
          {t('logo.name')}
          <TextInput value={name} placeholder={t('logo.name.example')} maxLength={40} onChange={(event) => setName(event.target.value)} data-testid="design-logo-name" />
        </label>
        <label>
          {t('logo.line')}
          <TextInput value={line} maxLength={60} onChange={(event) => setLine(event.target.value)} data-testid="design-logo-line" />
        </label>
        <label>
          {t('logo.about')}
          <TextInput value={about} placeholder={t('logo.about.example')} maxLength={60} onChange={(event) => setAbout(event.target.value)} data-testid="design-logo-about" />
        </label>
      </div>
      <div className="design-drafts" data-testid="design-logos">
        {plans.map((plan, at) => (
          <DraftCard key={`${plan.arrangement} ${at}`} plan={plan} name={arrangementOf(plan.arrangement)?.name[language] ?? ''} onPick={onPick} testId="design-ready" />
        ))}
      </div>
      {title && plans.length >= count ? (
        <Button size="sm" variant="secondary" onClick={() => setCount(count + LOGOS)} data-testid="design-logo-more">
          {t('logo.more')}
        </Button>
      ) : null}
    </>
  )
}

/** `fresh`: the design has nothing in it, so each is shown at its own size and in its own colors. */
export function ReadyDesigns({ onPick, fresh = false }: { onPick: (plan: Plan) => void; fresh?: boolean }) {
  const openDesign = useDesign()
  const { design, language, t } = openDesign
  const [kind, setKind] = useState<Kind>('poster')
  const page = useView((now) => now.page)
  const plans = useMemo(() => {
    const on = activePage(openDesign) ?? null
    const bound = fresh ? null : boundColors(openDesign, on)
    return ready(language).filter((plan) => plan.kind === kind).map((plan) => (fresh ? plan : keeping(sizedFor(plan, on), bound)))
  }, [design, fresh, kind, language, page])
  return (
    <>
      <div className="design-chips" role="group">
        {KINDS.map((one) => (
          <button key={one} type="button" className="design-chip" aria-pressed={kind === one} onClick={() => setKind(one)} data-testid={`design-ready-kind-${one}`}>
            {t(`kind.${one}`)}
          </button>
        ))}
      </div>
      {kind === 'logo' ? (
        <LogoMaker onPick={onPick} fresh={fresh} />
      ) : (
        <div className="design-drafts" data-testid="design-ready-list">
          {plans.map((plan) => (
            <DraftCard key={`${plan.arrangement} ${plan.words.title}`} plan={plan} name={plan.words.title.replace(/\n/g, ' ')} onPick={onPick} testId="design-ready" />
          ))}
        </div>
      )}
    </>
  )
}
