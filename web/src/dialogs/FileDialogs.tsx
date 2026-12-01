/**
 * The File and Text dialogs (2.7 §4.1, §4.6-§4.8): Color profile, Missing fonts, Import report,
 * and the kit's About (upstream's About is Kition's; this one names the kit, its version and
 * licence). Export is the editor frame's export dialog (KitCommon CM-F7).
 */
import { useState } from 'react'
import manifest from '../../../kit.json'
import { useDesignKit, useQuery } from '../kit/hooks'
import { Button, RadioGroup, Dialog } from '@kition/tessera/ui'
import { own } from '../menus/strings'
import { Caption } from './Caption'

const PROFILES = [
  { id: 'srgb', label: 'sRGB' },
  { id: 'displayP3', label: 'Display P3' },
] as const

/** Color profile (§4.6): the file's profile; another one converts (Keep appearance) or reinterprets (Keep values). */
export function ColorProfileDialog({ onClose }: { onClose: () => void }) {
  const { t, run, inspect, refresh } = useDesignKit()
  const current = inspect.colorProfile === 'displayP3' || inspect.colorProfile === 'display-p3' ? 'displayP3' : 'srgb'
  const [chosen, setChosen] = useState<string>(current)
  const label = (id: string) => PROFILES.find((profile) => profile.id === id)?.label ?? id
  const apply = async (convert: boolean) => {
    if (await run('file.colorProfile', { profile: chosen, convert })) {
      await refresh()
      onClose()
    }
  }
  return (
    <Dialog title={t('Color profile')} width={340} modal={false} escapeFrom="anywhere" closeButton portal onClose={onClose} testId="design-dialog-color-profile" className="design-dialog">
      <Caption tone="secondary">{t('Color values in this file are in this color space.')}</Caption>
      {/* 8 px around the radios (`add_space(8)`), 24 px rows 6 apart. */}
      <div style={{ margin: '8px 0' }}>
        <RadioGroup
          label={t('Color profile')}
          size="2xs"
          value={chosen}
          onChange={setChosen}
          options={PROFILES.map((profile) => ({ value: profile.id, label: profile.id === current ? t('{profile} (current)', { profile: profile.label }) : profile.label, testId: `design-profile-${profile.id}` }))}
        />
      </div>
      {chosen === current ? (
        <Caption tone="secondary">{t('Choose another profile to change it.')}</Caption>
      ) : (
        <>
          <Caption>{t('Keep appearance converts every color value to {profile} so colors look the same. Keep values leaves the numbers as they are, so colors shift.', { profile: label(chosen) })}</Caption>
          {chosen !== 'srgb' ? <Caption tone="secondary" style={{ marginTop: 4 }}>{t('The canvas previews colors in sRGB; exported PNG, JPG and WebP files are tagged Display P3.')}</Caption> : null}
          <div className="design-dialog-buttons" style={{ marginTop: 12 }}>
            <Button size="2xs" variant="primary" onClick={() => void apply(true)} data-testid="design-profile-convert">
              {t('Keep appearance')}
            </Button>
            <Button size="2xs" onClick={() => void apply(false)} data-testid="design-profile-keep">
              {t('Keep values')}
            </Button>
          </div>
        </>
      )}
    </Dialog>
  )
}

/** Missing fonts (§4.7): the families the file names that the editor lacks, with their text layers. */
export function MissingFontsDialog({ onClose }: { onClose: () => void }) {
  const { t } = useDesignKit()
  const missing = useQuery<{ families: Array<{ family: string; layers: number }> }>('missingFonts')
  return (
    <Dialog title={t('Missing fonts')} width={380} modal={false} escapeFrom="anywhere" closeButton portal onClose={onClose} testId="design-dialog-missing-fonts" className="design-dialog">
      {/* The default labels: regular 12 (`text`; the layer counts `text_secondary`). */}
      {!missing ? (
        <div className="design-dialog-label">{t('Checking the fonts installed on this computer…')}</div>
      ) : !missing.families.length ? (
        <div className="design-dialog-label">{t('All the fonts this file uses are installed')}</div>
      ) : (
        <>
          <Caption tone="secondary">{t("This file uses fonts that aren't installed on this computer. Their text is drawn in a fallback font until you install them.")}</Caption>
          <div className="design-dialog-list" style={{ marginTop: 6 }}>
            {missing.families.map((font) => (
              <div key={font.family} className="design-dialog-row design-dialog-label" style={{ minHeight: 0 }}>
                <span>{font.family}</span>
                <span data-tone="secondary">{font.layers === 0 ? t('only in a text style or variable') : t('{n} text layers', { n: font.layers })}</span>
              </div>
            ))}
          </div>
        </>
      )}
      <div className="design-dialog-buttons" style={{ marginTop: 12 }}>
        <Button size="2xs" variant="primary" onClick={onClose} data-testid="design-missing-close">
          {t('Close')}
        </Button>
      </div>
    </Dialog>
  )
}

type Summary = { name?: string; pages?: number; layers?: number; images?: number }

const MAX_NOTES = 500
const MAX_NOTE_CHARS = 2000

/** Import report (§4.8): what an import added and its compatibility notes. */
export function ImportReportDialog({ data, onClose }: { data: Record<string, unknown>; onClose: () => void }) {
  const designKit = useDesignKit()
  const { t } = designKit
  const summary = (data.summary ?? {}) as Summary
  const notes = (Array.isArray(data.warnings) ? data.warnings : []).map((note) => (typeof note === 'string' ? note : JSON.stringify(note)))
  const shown = notes.slice(0, MAX_NOTES).map((note) => {
    const text = t(note).slice(0, MAX_NOTE_CHARS)
    return text.charAt(0).toUpperCase() + text.slice(1)
  })
  const counts = [`${t('Pages')}: ${summary.pages ?? 0}`, `${t('Layers')}: ${summary.layers ?? 0}`, `${t('Images')}: ${summary.images ?? 0}`].join(' · ')
  return (
    <Dialog
      title={t('Import report')}
      width={420}
      modal={false}
      escapeFrom="anywhere"
      closeButton
      portal
      onClose={onClose}
      testId="design-dialog-import-report"
      actions={
        <Button size="2xs" variant="primary" onClick={onClose}>
          {t('Close')}
        </Button>
      }
      className="design-dialog"
    >
      <span className="design-dialog-strong">{String(summary.name ?? data.name ?? t('Imported document'))}</span>
      <Caption>{t(data.how === 'placed' ? 'Placed on the current page' : 'Pages added to the document')}</Caption>
      <Caption>{counts}</Caption>
      <div style={{ height: 8 }} />
      {!shown.length ? (
        <Caption>{t('No compatibility warnings reported')}</Caption>
      ) : (
        <>
          <span className="design-dialog-strong">{t('Compatibility notes')}</span>
          <Caption tone="secondary">{own(designKit, 'import.notes')}</Caption>
          <div className="design-dialog-list" style={{ marginTop: 4 }}>
            {shown.map((note, index) => (
              <Caption key={index}>{note}</Caption>
            ))}
          </div>
          {notes.length > MAX_NOTES ? <Caption>{t('{n} more notes omitted from this report', { n: notes.length - MAX_NOTES })}</Caption> : null}
        </>
      )}
    </Dialog>
  )
}

/** About (Help menu of the `?` button): the kit's name, version and licence (Kition's own About covers the app). */
export function AboutDialog({ onClose }: { onClose: () => void }) {
  const designKit = useDesignKit()
  const { t } = designKit
  return (
    <Dialog title={t('About Kition Design')} width={660} modal={false} escapeFrom="anywhere" closeButton portal onClose={onClose} testId="design-dialog-about" className="design-dialog">
      <span className="design-dialog-strong" style={{ fontSize: 18 }}>
        Kition Design
      </span>
      <Caption tone="secondary">{t('Version {version}', { version: manifest.version })}</Caption>
      <div style={{ height: 12 }} />
      <Caption>{own(designKit, 'about.blurb')}</Caption>
      <Caption tone="secondary">{own(designKit, 'about.license')}</Caption>
    </Dialog>
  )
}
