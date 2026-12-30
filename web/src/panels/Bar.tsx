/** The bar over the page: the few settings people change most, of what is chosen; all others are a press away. */
import { useState } from 'react'
import { Button, IconButton, Popover, PopoverContent, PopoverTrigger, Segmented, Spinner } from '@kition/base/editor'
import { ComboInput } from '@kition/tessera/ui'
import { BoldIcon, CopyIcon, MinusIcon, PlusIcon, ReplaceIcon, ScalingIcon, SlidersHorizontalIcon, SparklesIcon, TextAlignCenterIcon, TextAlignEndIcon, TextAlignStartIcon, TrashIcon } from '@kition/tessera/icons/react'
import { MOST, useDetails, type Detail } from '../design/details'
import { laidOutBy, sizeName, type Layer, type Page } from '../design/model'
import { askToRewrite, canAsk, REWRITES, type Refusal, type Rewrite } from '../make/ask'
import { readPage } from '../make/place'
import { useDesign, useHand, useView } from '../openDesign'
import { deleteChosen, duplicateChosen } from '../view/actions'
import { activePage, replacePicture } from '../view/add'
import { alike, differ, NumberOf } from './fields'
import { useLetters } from './letters'
import { RefusalNote } from './Make'
import { PaintField, type Picked } from './PaintField'
import { usePictureFiles } from './usePictureFiles'

const fillOf = (picked: Picked) => ('swatch' in picked ? { fillSwatch: picked.swatch } : 'paint' in picked ? { fill: picked.paint } : { fill: { none: true } })

export function Bar() {
  const openDesign = useDesign()
  const { view, t } = openDesign
  const selected = useView((now) => now.selected)
  const more = useView((now) => now.more)
  useView((now) => now.page)
  const details = useDetails(selected)
  const page = activePage(openDesign)
  const chosen = selected.length > 0 && details !== null && details.length > 0
  return (
    <div className="design-bar" role="toolbar" aria-label={t('bar.label')} data-testid="design-bar">
      {selected.length > MOST ? <span className="design-bar-word">{t('chosen.most', { count: selected.length, most: MOST })}</span> : null}
      {chosen ? <LayerBar key={selected.join(' ')} details={details} /> : page && !selected.length ? <PageBar key={page.id} page={page} /> : null}
      <Button size="sm" variant="ghost" pressed={more} onClick={() => view.set({ more: !more })} data-testid="design-bar-more">
        <SlidersHorizontalIcon size={14} /> {t('bar.more')}
      </Button>
    </div>
  )
}

function PageBar({ page }: { page: Page }) {
  const { design, view, morePages, t } = useDesign()
  const hand = useHand()
  const paint = page.fillSwatch ? { color: design.swatches.find(({ id }) => id === page.fillSwatch)?.color ?? { rgb: '#FFFFFF' } } : page.fill?.none ? null : (page.fill ?? { color: { rgb: '#FFFFFF' } })
  return (
    <>
      <PaintField label={t('page.background')} paint={paint} {...(page.fillSwatch ? { swatch: page.fillSwatch } : {})} gradient none bare onPick={(picked, final) => hand.change([{ command: 'page.set', params: { id: page.id, ...fillOf(picked) } }], final)} testId="design-bar-page-fill" />
      <span className="design-bar-word">{t('page.background')}</span>
      {morePages ? (
        <Button size="sm" variant="ghost" onClick={() => view.set({ sizes: { kind: 'adapt', page: page.source ?? page.id } })} data-testid="design-bar-size">
          <ScalingIcon size={14} /> {sizeName(page.size)}
        </Button>
      ) : null}
    </>
  )
}

const everyIn = (layer: Layer): Layer[] => layer.layers.flatMap((inner) => [inner, ...everyIn(inner)])
/** The most colors of a drawing that are offered. */
const COLORS = 4

/** The colors of a drawing, such as a mark: each changes all that has it. */
function DrawingColors({ shapes }: { shapes: readonly string[] }) {
  const { t } = useDesign()
  const hand = useHand()
  const details = useDetails(shapes)
  // While one is picked it may become the same as another: they stay apart, as they were when the drawing was chosen.
  const [parts, setParts] = useState<readonly (readonly string[])[] | null>(null)
  if (details && !parts) {
    const all = new Map<string, string[]>()
    for (const { id, fillSwatch, drawn } of details) {
      if (!drawn.fill || drawn.fill.none) continue
      const color = fillSwatch ?? JSON.stringify(drawn.fill)
      all.set(color, [...(all.get(color) ?? []), id])
    }
    setParts([...all.values()].slice(0, COLORS))
  }
  if (shapes.length > MOST) return <span className="design-bar-word">{t('chosen.most', { count: shapes.length, most: MOST })}</span>
  return parts?.map((ids, at) => {
    const one = details?.find(({ id }) => id === ids[0])
    const label = parts.length > 1 ? `${t('fill')} ${at + 1}` : t('fill')
    return <PaintField key={at} label={label} paint={one?.drawn.fill ?? null} {...(one?.fillSwatch ? { swatch: one.fillSwatch } : {})} gradient bare onPick={(picked, final) => hand.change([{ command: 'layer.set', params: { ids, ...fillOf(picked) } }], final)} testId={`design-bar-fill-${at}`} />
  })
}

function LayerBar({ details }: { details: readonly Detail[] }) {
  const openDesign = useDesign()
  const { assets, design, views, t } = openDesign
  const hand = useHand()
  const ask = usePictureFiles()
  const kind = alike(details, (detail) => detail.kind)
  const [one] = details
  if (!one) return null
  const swatch = alike(details, (detail) => detail.fillSwatch)
  const fill = alike(details, ({ drawn }) => drawn.fill)
  const filled = details.every((detail) => detail.kind === 'shape' || (detail.kind === 'frame' && detail.drawn.fill && !detail.drawn.fill.none))
  const layer = details.length === 1 ? design.layers.get(one.id) : undefined
  const inner = layer ? everyIn(layer) : []
  const drawing = inner.length > 0 && inner.every(({ kind: of }) => of === 'shape' || of === 'group' || of === 'frame')
  // Words that stand alone in a box of color, such as a button: its color is theirs too.
  const holder = layer?.kind === 'text' ? laidOutBy(design, layer) : null
  const box = holder && holder.layers.length === 1 && !views.get(holder.page)?.plain.has(holder.id) ? holder : null
  return (
    <>
      {kind === 'text' ? <TextBar details={details} /> : null}
      {box ? <DrawingColors shapes={[box.id]} /> : null}
      {drawing ? <DrawingColors shapes={inner.filter(({ kind: of }) => of !== 'group').map(({ id }) => id)} /> : null}
      {filled ? (
        <PaintField label={t('fill')} paint={fill?.none ? null : (fill ?? null)} {...(swatch ? { swatch } : {})} mixed={differ(details, ({ drawn }) => drawn.fill)} gradient none bare onPick={(picked, final) => hand.change([{ command: 'layer.set', params: { ids: details.map(({ id }) => id), ...fillOf(picked) } }], final)} testId="design-bar-fill" />
      ) : null}
      {kind === 'image' && details.length === 1 ? (
        <Button size="sm" variant="ghost" onClick={() => void ask(false).then(([file]) => (file ? replacePicture(openDesign, assets, one.id, file) : undefined))} data-testid="design-bar-replace">
          <ReplaceIcon size={14} /> {t('picture.replace')}
        </Button>
      ) : null}
      <span className="design-bar-line" aria-hidden />
      <IconButton icon={CopyIcon} label={t('duplicate')} size="sm" onClick={() => void duplicateChosen(openDesign)} data-testid="design-bar-duplicate" />
      <IconButton icon={TrashIcon} label={t('delete')} size="sm" onClick={() => void deleteChosen(openDesign)} data-testid="design-bar-delete" />
    </>
  )
}

function TextBar({ details }: { details: readonly Detail[] }) {
  const { host, t } = useDesign()
  const hand = useHand()
  const { fonts, seen, give, pick, family, weight, color, swatch } = useLetters(details)
  const size = alike(details, seen('fontSize'))
  const bold = (weight ?? 400) >= 600
  const heavy = fonts.find(({ fontFamily }) => fontFamily === family)?.weights
  const canBold = !heavy?.length || heavy.some(({ to }) => to >= 600)
  const step = (by: number) => size && give({ fontSize: Math.max(1, Math.round(size * by)) }, true)
  const [one] = details
  return (
    <>
      <ComboInput
        label={t('text.font')}
        value={family ?? ''}
        placeholder={t('mixed')}
        options={fonts.map(({ fontFamily, names }) => ({ value: fontFamily, label: names?.length ? `${fontFamily} · ${names[0]}` : fontFamily, keywords: names?.join(' ') ?? '' }))}
        onCommit={(fontFamily) => fontFamily && fontFamily !== family && give({ fontFamily }, true)}
        filter
        size="sm"
        width={168}
        testId="design-bar-font"
      />
      <span className="design-bar-size">
        <IconButton icon={MinusIcon} label={t('bar.smaller')} size="sm" onClick={() => step(1 / 1.1)} data-testid="design-bar-smaller" />
        <NumberOf label={t('bar.size')} details={details} of={seen('fontSize')} min={1} max={5000} precision={0} onSet={(fontSize, final) => give({ fontSize }, final)} testId="design-bar-font-size" />
        <IconButton icon={PlusIcon} label={t('bar.larger')} size="sm" onClick={() => step(1.1)} data-testid="design-bar-larger" />
      </span>
      <PaintField label={t('text.color')} paint={color ? { color } : null} {...(swatch ? { swatch } : {})} mixed={differ(details, seen('color'))} bare onPick={pick} testId="design-bar-color" />
      <IconButton icon={BoldIcon} label={t('bar.bold')} size="sm" pressed={bold} disabled={!canBold} onClick={() => give({ fontWeight: bold ? 400 : 700 }, true)} data-testid="design-bar-bold" />
      <Segmented
        label={t('text.align')}
        value={alike(details, ({ drawn }) => drawn.align ?? 'left') ?? null}
        segments={[
          { value: 'left', icon: TextAlignStartIcon, label: t('text.left') },
          { value: 'center', icon: TextAlignCenterIcon, label: t('text.center') },
          { value: 'right', icon: TextAlignEndIcon, label: t('text.right') },
        ]}
        onChange={(align) => hand.change(details.map(({ id }) => ({ command: 'text.set', params: { id, align } })), true)}
        testId="design-bar-align"
      />
      {one && details.length === 1 && canAsk(host) ? <Rewriting detail={one} /> : null}
    </>
  )
}

/** Other words for a text from the person's model: they pick one of three, or none. */
function Rewriting({ detail }: { detail: Detail }) {
  const openDesign = useDesign()
  const { host, run, t } = openDesign
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState<Rewrite | null>(null)
  const [options, setOptions] = useState<readonly string[]>([])
  const [refusal, setRefusal] = useState<Refusal | null>(null)
  const text = detail.text ?? detail.drawn.text ?? ''
  const ask = async (how: Rewrite) => {
    if (busy) return
    setBusy(how)
    setOptions([])
    setRefusal(null)
    const page = activePage(openDesign)
    const around = page ? ((await readPage(openDesign, page))?.texts ?? []).filter(({ id }) => id !== detail.id).map(({ text: other, drawn }) => other ?? drawn.text ?? '').join('\n') : ''
    const answer = await askToRewrite(host, how, text, around)
    if (answer.ok) setOptions(answer.value)
    else setRefusal(answer)
    setBusy(null)
  }
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button size="sm" variant="ghost" data-testid="design-rewrite">
          <SparklesIcon size={14} /> {t('bar.rewrite')}
        </Button>
      </PopoverTrigger>
      <PopoverContent className="design-rewrite" align="start" data-testid="design-rewrite-menu">
        <div className="design-chips">
          {REWRITES.map((how) => (
            <button key={how} type="button" className="design-chip" aria-pressed={busy === how} disabled={busy !== null || !text.trim()} onClick={() => void ask(how)} data-testid={`design-rewrite-${how}`}>
              {t(`rewrite.${how}`)}
            </button>
          ))}
        </div>
        {busy ? (
          <p className="design-note">
            <Spinner size={14} /> {t('rewrite.busy')}
          </p>
        ) : null}
        {options.map((option) => (
          <button
            key={option}
            type="button"
            className="design-option"
            onClick={() => {
              setOpen(false)
              setOptions([])
              void run('text.set', { id: detail.id, text: option, fit: true, ...(detail.ranges?.length ? { ranges: null } : {}) })
            }}
            data-testid="design-rewrite-option"
          >
            {option}
          </button>
        ))}
        {refusal ? <RefusalNote refusal={refusal} /> : null}
      </PopoverContent>
    </Popover>
  )
}
