/** What an empty design shows: what it can be, for its page to have the right size. */
import { useState } from 'react'
import { Button } from '@kition/base/editor'
import { PRESETS } from '../design/sizes'
import { useDesign } from '../openDesign'
import { SizeCards } from './SizeCards'

export function Start({ onDone }: { onDone: () => void }) {
  const { design, run, view, t } = useDesign()
  const page = design.pages[0]
  const now = PRESETS.find(({ width, height }) => page && page.size.width === width && page.size.height === height)
  const [picked, setPicked] = useState(now?.name ?? '')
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
  return (
    <div className="design-start" data-testid="design-start">
      <div className="design-start-inner">
        <h2>{t('start.title')}</h2>
        <p className="design-note">{t('start.hint')}</p>
        <SizeCards
          chosen={picked ? [picked] : []}
          onPick={({ name }) => {
            setPicked(name)
            void start(name)
          }}
        />
        <Button size="sm" variant="ghost" onClick={onDone} data-testid="design-start-blank">
          {t('start.blank')}
        </Button>
      </div>
    </div>
  )
}
