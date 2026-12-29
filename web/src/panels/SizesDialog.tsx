/** Asks for sizes: one for a new page, any number for a page to be made in them too. */
import { useState } from 'react'
import { Button, Dialog, NumberField, toast } from '@kition/base/editor'
import { pageOf } from '../design/model'
import { LEAST_SIDE, MOST_SIDE, PRESETS, type Preset } from '../design/sizes'
import { useView, useDesign, type Step } from '../openDesign'
import { SizeCards } from './SizeCards'

type Wanted = { name: string; width: number; height: number }

export function SizesDialog() {
  const sizes = useView((now) => now.sizes)
  return sizes ? <Sizes key={sizes.kind} /> : null
}

function Sizes() {
  const { design, view, steps, t } = useDesign()
  const sizes = useView((now) => now.sizes)
  const source = sizes?.kind === 'adapt' ? pageOf(design, sizes.page) : undefined
  const [picked, setPicked] = useState<readonly string[]>([])
  const [own, setOwn] = useState<{ width: number | null; height: number | null }>({ width: null, height: null })
  const [busy, setBusy] = useState(false)
  const adapts = source !== undefined
  // The sizes the design has already, of the page and of those that follow it.
  const there = source ? design.pages.filter((page) => page.id === source.id || page.source === source.id).map(({ size }) => size) : []
  const close = () => view.set({ sizes: null })

  const make = async (wanted: readonly Wanted[]) => {
    if (!wanted.length || busy) return
    setBusy(true)
    const answers = await steps(wanted.map((size): Step => (source ? { command: 'page.adapt', params: { id: source.id, ...size } } : { command: 'page.insert', params: size })))
    setBusy(false)
    const ids = (answers ?? []).flatMap(({ id }) => (typeof id === 'string' ? [id] : []))
    if (!ids.length) return
    view.set({ page: ids[0] ?? null, selected: [], editing: null, sizes: null })
    if (answers?.some(({ needsReview }) => needsReview === true)) toast.info(t('sizes.review'))
  }
  const ownSize = own.width && own.height ? { name: `${own.width} × ${own.height}`, width: own.width, height: own.height } : null
  const wanted: Wanted[] = [...PRESETS.filter(({ name }) => picked.includes(name)).map(({ name, width, height }) => ({ name: t(`size.${name}`), width, height })), ...(ownSize ? [ownSize] : [])]
  const pick = ({ name }: Preset) => setPicked((now) => (now.includes(name) ? now.filter((one) => one !== name) : adapts ? [...now, name] : [name]))

  return (
    <Dialog
      title={t(adapts ? 'sizes.adapt' : 'sizes.insert')}
      description={t(adapts ? 'sizes.adaptHint' : 'sizes.insertHint')}
      onClose={close}
      width={640}
      closeButton
      testId="design-sizes"
      actions={
        <>
          <Button size="sm" onClick={close}>
            {t('cancel')}
          </Button>
          <Button size="sm" variant="primary" disabled={!wanted.length} loading={busy} onClick={() => void make(wanted)} data-testid="design-sizes-make">
            {adapts ? t(wanted.length === 1 ? 'sizes.make.one' : 'sizes.make.other', { count: wanted.length }) : t('page.new')}
          </Button>
        </>
      }
    >
      <div className="design-sizes">
        <SizeCards chosen={picked} off={there} onPick={pick} />
        <section className="design-scene" aria-label={t('sizes.own')}>
          <h3>{t('sizes.own')}</h3>
          <div className="design-pair">
            {(['width', 'height'] as const).map((side) => (
              <NumberField key={side} label={t(side)} value={own[side]} min={LEAST_SIDE} max={MOST_SIDE} precision={0} placeholder="–" onEmpty={() => setOwn((now) => ({ ...now, [side]: null }))} onChange={(value) => setOwn((now) => ({ ...now, [side]: value }))} testId={`design-own-${side}`} />
            ))}
          </div>
        </section>
      </div>
    </Dialog>
  )
}
