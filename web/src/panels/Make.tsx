/** The model's box: a sentence becomes four designs to pick from, or changes the page. */
import { useMemo, useRef, type KeyboardEvent } from 'react'
import { Button, Segmented, Switch, Textarea, base64, toast } from '@kition/base/editor'
import { SparklesIcon } from '@kition/tessera/icons/react'
import { MOST_ASKED, type Refusal } from '../make/ask'
import type { Plan } from '../make/plan'
import { arrangementOf, KINDS } from '../make/kinds'
import { AT_ONCE, changePage, makeNew } from '../make/session'
import { variations } from '../make/vary'
import { useDesign, useView } from '../openDesign'
import { activePage } from '../view/add'
import { useStore } from '../view/store'
import { DraftCard } from './DraftCard'
import { sayPlaced, useGiveUp } from './usePut'

const EXAMPLES = ['ai.example', 'ai.example.2', 'ai.example.3'] as const

/** Why the model did not answer, in words the person can act on. */
export function RefusalNote({ refusal: { reason, message } }: { refusal: Refusal }) {
  const { t } = useDesign()
  // The host says itself which model or account is missing.
  const said = reason === 'unavailable' && message ? message : t(`ai.${reason}`)
  return (
    <p className="design-refusal" role="alert" data-testid="design-ai-refusal">
      {said}
    </p>
  )
}

/** The kinds of designs, one of them chosen or none. */
export function KindChips({ value, onChange, testId }: { value: string | null; onChange: (kind: (typeof KINDS)[number]) => void; testId: string }) {
  const { t } = useDesign()
  return (
    <div className="design-chips" role="group">
      {KINDS.map((kind) => (
        <button key={kind} type="button" className="design-chip" aria-pressed={value === kind} onClick={() => onChange(kind)} data-testid={`${testId}-${kind}`}>
          {t(`kind.${kind}`)}
        </button>
      ))}
    </div>
  )
}

export function MakeBox({ large = false }: { large?: boolean }) {
  const openDesign = useDesign()
  const latest = useRef(openDesign)
  latest.current = openDesign
  const { making, t } = openDesign
  const giveUp = useGiveUp()
  useView((now) => now.page)
  const { text, mode, pictured, busy, refusal, wish } = useStore(making, (now) => now)
  const changes = !large && mode === 'change' && (activePage(openDesign)?.layers.length ?? 0) > 0
  const go = () => {
    if (!text.trim() || busy) return
    if (!changes) void makeNew(openDesign, base64)
    else
      void changePage(openDesign, () => latest.current, giveUp).then((placed) => {
        if (!placed) return
        if (!placed.isNew) toast.success(t('ai.changed'))
        sayPlaced(placed, latest.current)
      })
  }
  const keys = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    // Enter sends, as in a chat; with Shift it is another line. An input method uses it for its own.
    if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return
    event.preventDefault()
    go()
  }
  const written = !(activePage(openDesign)?.layers.length ?? 0)
  return (
    <div className="design-make" data-large={large} data-testid="design-ai">
      {large || written ? null : (
        <Segmented
          label={t('side.ai')}
          value={changes ? 'change' : 'new'}
          segments={[{ value: 'change', label: t('ai.change') }, { value: 'new', label: t('ai.new') }]}
          fill
          onChange={(next) => making.set({ mode: next === 'change' ? 'change' : 'new', refusal: null })}
          testId="design-ai-mode"
        />
      )}
      <Textarea aria-label={t('ai.title')} placeholder={t(changes ? 'ai.change.example' : 'ai.example')} value={text} rows={large ? 2 : 3} maxLength={MOST_ASKED} onChange={(event) => making.set({ text: event.target.value })} onKeyDown={keys} data-testid="design-ai-text" />
      <div className="design-make-go">
        {changes ? null : (
          <label className="design-switch">
            <Switch aria-label={t('ai.picture')} checked={pictured} onCheckedChange={(on) => making.set({ pictured: on })} data-testid="design-ai-pictured" />
            <span>{t('ai.picture')}</span>
          </label>
        )}
        <Button variant="primary" size={large ? 'md' : 'sm'} disabled={!text.trim()} loading={busy !== null} onClick={go} data-testid="design-ai-go">
          {busy ? null : <SparklesIcon size={14} />} {busy ? t(`ai.${busy}`) : t(changes ? 'ai.change.go' : 'ai.make')}
        </Button>
      </div>
      {refusal ? <RefusalNote refusal={refusal} /> : null}
      {!text && !busy && !wish && !changes ? (
        <ul className="design-examples">
          {EXAMPLES.map((example) => (
            <li key={example}>
              <button type="button" onClick={() => making.set({ text: t(example) })} data-testid="design-ai-example">
                {t(example)}
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  )
}

/** What the model's words became. More of them cost nothing: only the arrangement and the look change. */
export function MadeDesigns({ onPick, chosen }: { onPick: (plan: Plan) => void; chosen: Plan | null }) {
  const { making, language, t } = useDesign()
  const wish = useStore(making, (now) => now.wish)
  const shown = useStore(making, (now) => now.shown)
  const plans = useMemo(() => (wish ? variations(wish, 0, shown) : []), [shown, wish])
  if (!wish) return null
  return (
    <section aria-label={t('ai.results')} data-testid="design-ai-results">
      <h3 className="design-heading">{t('ai.results')}</h3>
      <div className="design-drafts">
        {plans.map((plan, at) => (
          <DraftCard key={at} plan={plan} chosen={chosen === plan} name={`${arrangementOf(plan.arrangement)?.name[language] ?? ''} · ${plan.look.name[language]}`} onPick={onPick} testId="design-ai-draft" />
        ))}
      </div>
      <Button size="sm" variant="secondary" onClick={() => making.set({ shown: shown + AT_ONCE })} data-testid="design-ai-more">
        {t('ai.more')}
      </Button>
    </section>
  )
}
