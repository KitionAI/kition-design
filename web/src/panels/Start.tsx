/** What an empty design shows: say what it is to be, begin with a ready one, or take an empty page. */
import { Button } from '@kition/base/editor'
import { canAsk } from '../make/ask'
import type { Plan } from '../make/build'
import { putPlan } from '../make/place'
import { PRESETS } from '../design/sizes'
import { useDesign } from '../openDesign'
import { useStore } from '../view/store'
import type { Side } from '../view/view'
import { MadeDesigns, MakeBox } from './Make'
import { ReadyDesigns } from './Ready'
import { SizeCards } from './SizeCards'

export function Start({ onDone: close }: { onDone: () => void }) {
  const openDesign = useDesign()
  const { design, host, language, making, run, view, t } = openDesign
  const wish = useStore(making, (now) => now.wish)
  const page = design.pages[0]
  const now = PRESETS.find(({ width, height }) => page && page.size.width === width && page.size.height === height)
  const onDone = () => {
    // The kind that was chosen here is no rule for what is asked for later.
    making.set({ kind: null })
    close()
  }
  const start = async (name: string) => {
    const preset = PRESETS.find((one) => one.name === name)
    if (preset && preset.name !== now?.name) {
      const { width, height } = preset
      const answer = page ? await run('page.set', { id: page.id, width, height }) : await run('page.insert', { width, height, name: t(`size.${name}`) })
      if (!answer) return
      if (typeof answer.id === 'string') view.set({ page: answer.id })
    }
    onDone()
  }
  const put = (side: Side) => (plan: Plan) =>
    void putPlan(openDesign, plan, page ?? null, language, page?.name ?? t(`kind.${plan.kind}`)).then((done) => {
      if (!done) return
      view.set({ side })
      onDone()
    })
  return (
    <div className="design-start" data-testid="design-start">
      <div className="design-start-inner">
        <h2>{t('start.title')}</h2>
        {canAsk(host) ? (
          <>
            <MakeBox large />
            <MadeDesigns onPick={put('ai')} chosen={null} />
          </>
        ) : null}
        {wish ? null : (
          <section aria-label={t('side.ready')}>
            <h3 className="design-heading">{t('start.ready')}</h3>
            <ReadyDesigns onPick={put('style')} onKind={(kind) => making.set({ kind })} fresh />
          </section>
        )}
        <section className="design-start-sizes" aria-label={t('start.sizes')}>
          <div className="design-start-blank">
            <h3 className="design-heading">{t('start.sizes')}</h3>
            <Button size="sm" variant="ghost" onClick={onDone} data-testid="design-start-blank">
              {t('start.blank')}
            </Button>
          </div>
          <SizeCards chosen={now ? [now.name] : []} onPick={({ name }) => void start(name)} />
        </section>
      </div>
    </div>
  )
}
