/** What an empty design shows: begin with a ready design, or take an empty page. */
import { Button } from '@kition/base/editor'
import type { Plan } from '../make/plan'
import { putPlan } from '../make/place'
import { PRESETS } from '../design/sizes'
import { useDesign } from '../openDesign'
import { ReadyDesigns } from './Ready'
import { SizeCards } from './SizeCards'

export function Start({ onDone }: { onDone: () => void }) {
  const openDesign = useDesign()
  const { design, language, run, view, t } = openDesign
  const page = design.pages[0]
  const now = PRESETS.find(({ width, height }) => page && page.size.width === width && page.size.height === height)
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
  const put = (plan: Plan) =>
    void putPlan(openDesign, plan, page ?? null, language, page?.name ?? t(`kind.${plan.kind}`)).then((done) => {
      if (!done) return
      view.set({ side: 'style' })
      onDone()
    })
  return (
    <div className="design-start" data-testid="design-start">
      <div className="design-start-inner">
        <h2>{t('start.title')}</h2>
        <section aria-label={t('side.ready')}>
          <h3 className="design-heading">{t('start.ready')}</h3>
          <ReadyDesigns onPick={put} fresh />
        </section>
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
