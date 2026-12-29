/** What can be put on the page: words, elements and pictures. One press puts it in the middle. */
import { Button, KitElement, PanelSection } from '@kition/base/editor'
import { FileInputIcon, ImagePlusIcon } from '@kition/tessera/icons/react'
import { MARKS } from '../make/marks'
import { useDesign } from '../openDesign'
import { railTools } from '../tools'
import { activePage, addMark, addPictures, addSample, drawThere, importPages, type Sample } from '../view/add'
import type { Tool } from '../view/view'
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
            <button key={mark.id} type="button" className="design-thing" title={mark.name[language]} aria-label={mark.name[language]} onClick={() => void addMark(openDesign, mark, mark.name[language])} data-testid="design-mark">
              <svg viewBox="0 0 100 100" width={28} height={28} aria-hidden>
                {mark.parts.map(({ d, paint, turn }, at) => (
                  <path key={at} d={d} className={`design-mark-${paint}`} {...(turn ? { transform: `rotate(${turn} 50 50)` } : {})} />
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
  const { assets, t } = openDesign
  const [ask, askImport] = [usePictureFiles(), useImportFile()]
  return (
    <div className="design-pictures">
      <Button variant="secondary" onClick={() => void ask(true).then((files) => (files.length ? addPictures(openDesign, assets, files) : undefined))} data-testid="design-pictures-add">
        <ImagePlusIcon size={16} /> {t('pictures.add')}
      </Button>
      <Button variant="secondary" onClick={() => void askImport().then((file) => (file ? importPages(openDesign, file) : undefined))} data-testid="design-pictures-import">
        <FileInputIcon size={16} /> {t('pictures.import')}
      </Button>
      <p className="design-note">{t('pictures.hint')}</p>
    </div>
  )
}

