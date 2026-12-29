/** What can be put on the page: words, elements and pictures. One press puts it in the middle. */
import { useState } from 'react'
import { Button, KitElement, PanelSection, Textarea } from '@kition/base/editor'
import { FileInputIcon, ImagePlusIcon, SparklesIcon } from '@kition/tessera/icons/react'
import { askForPicture, canAsk, type Refusal } from '../make/ask'
import { MARKS, markName } from '../make/marks'
import { outline } from '../make/outline'
import { useDesign } from '../openDesign'
import { railTools } from '../tools'
import { activePage, addMark, addPictures, addSample, drawThere, importPages, type Sample } from '../view/add'
import type { Tool } from '../view/view'
import { RefusalNote } from './Make'
import { useImportFile, usePictureFiles } from './usePictureFiles'

const SAMPLES: readonly Sample[] = ['title', 'subtitle', 'body']

export function AddWords() {
  const openDesign = useDesign()
  const { t } = openDesign
  return (
    <div className="design-samples">
      {SAMPLES.map((sample) => (
        <button key={sample} type="button" className="design-sample" data-sample={sample} onClick={() => void addSample(openDesign, sample, t(`words.sample.${sample}`))} data-testid={`design-add-${sample}`}>
          {t(`words.${sample}`)}
        </button>
      ))}
    </div>
  )
}

/** The tools of this panel, which the keys and the menu have too: from here they put the thing where there is room. */
const isOther = (id: string): boolean => id === 'frame' || id === 'code'

export function AddThings() {
  const openDesign = useDesign()
  const { language, t } = openDesign
  const tools = railTools(t)
  const list = (of: readonly { id: string; label: string; icon: (typeof tools)[number]['icon'] }[]) => (
    <div className="design-things">
      {of.map(({ id, label, icon: Icon }) => (
        <KitElement key={id} id={`tool:${id}`}>
          <button type="button" className="design-thing" title={label} aria-label={label} onClick={() => void drawThere(openDesign, id as Tool, label)} data-testid={`design-add-${id}`}>
            <Icon size={22} />
          </button>
        </KitElement>
      ))}
    </div>
  )
  return (
    <>
      <PanelSection id="panel:shapes" title={t('things.shapes')}>
        {list(tools.filter(({ id }) => id.startsWith('shape.')))}
      </PanelSection>
      <PanelSection id="panel:marks" title={t('things.marks')}>
        <div className="design-things" data-testid="design-marks">
          {MARKS.map((mark) => (
            <button key={mark.id} type="button" className="design-thing" title={markName(mark, language)} aria-label={markName(mark, language)} onClick={() => void addMark(openDesign, mark, markName(mark, language))} data-testid="design-mark">
              <svg viewBox="0 0 100 100" width={28} height={28} aria-hidden>
                {mark.parts.map(({ d, paint, turn }, at) => (
                  <path key={at} d={outline(d)} className={`design-mark-${paint}`} {...(turn ? { transform: `rotate(${turn} 50 50)` } : {})} />
                ))}
              </svg>
            </button>
          ))}
        </div>
      </PanelSection>
      <PanelSection id="panel:others" title={t('things.others')}>
        {list(tools.filter(({ id }) => isOther(id)))}
      </PanelSection>
    </>
  )
}

export function AddPictures() {
  const openDesign = useDesign()
  const { assets, host, t } = openDesign
  const [ask, askImport] = [usePictureFiles(), useImportFile()]
  const [wish, setWish] = useState('')
  const [busy, setBusy] = useState(false)
  const [refusal, setRefusal] = useState<Refusal | null>(null)
  const draw = async () => {
    const page = activePage(openDesign)
    if (!page || !wish.trim() || busy) return
    setBusy(true)
    setRefusal(null)
    const drawn = await askForPicture(host, wish.trim(), page.size)
    if (drawn.ok) await addPictures(openDesign, assets, [{ name: wish.trim().slice(0, 40), bytes: drawn.value.bytes }])
    else setRefusal(drawn)
    setBusy(false)
  }
  return (
    <div className="design-pictures">
      <Button variant="secondary" onClick={() => void ask(true).then((files) => (files.length ? addPictures(openDesign, assets, files) : undefined))} data-testid="design-pictures-add">
        <ImagePlusIcon size={16} /> {t('pictures.add')}
      </Button>
      <Button variant="secondary" onClick={() => void askImport().then((file) => (file ? importPages(openDesign, file) : undefined))} data-testid="design-pictures-import">
        <FileInputIcon size={16} /> {t('pictures.import')}
      </Button>
      <p className="design-note">{t('pictures.hint')}</p>
      {canAsk(host) ? (
        <section className="design-make" aria-label={t('pictures.draw')}>
          <h3 className="design-heading">{t('pictures.draw')}</h3>
          <Textarea aria-label={t('pictures.draw')} placeholder={t('pictures.draw.example')} value={wish} rows={3} maxLength={2000} onChange={(event) => setWish(event.target.value)} data-testid="design-draw-text" />
          <Button variant="primary" size="sm" disabled={!wish.trim()} loading={busy} onClick={() => void draw()} data-testid="design-draw-go">
            {busy ? null : <SparklesIcon size={14} />} {t(busy ? 'ai.drawing' : 'pictures.draw.go')}
          </Button>
          {refusal ? <RefusalNote refusal={refusal} /> : null}
        </section>
      ) : null}
    </div>
  )
}

