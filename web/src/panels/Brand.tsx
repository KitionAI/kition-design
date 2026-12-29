/** The brand: its colors and its text styles, and what uses them changes with them. */
import { useState } from 'react'
import { ColorPicker, IconButton, MenuButton, MenuItem, NumberField, PanelSection, Popover, PopoverContent, PopoverTrigger, RenameField, parseHex, rgbToHex, type RGB } from '@kition/base/editor'
import { SwatchButton } from '@kition/tessera/ui'
import { EllipsisIcon, PlusIcon } from '@kition/tessera/icons/react'
import type { Swatch, TextStyle } from '../design/model'
import { useHand, useDesign } from '../openDesign'

/** The color a new one of the brand begins with, by how many there are. */
const FIRST = ['#111827', '#2563EB', '#F59E0B', '#10B981', '#EF4444', '#8B5CF6']

export function Brand() {
  const { design, run, readOnly, t } = useDesign()
  return (
    <>
      <PanelSection
        id="panel:colors"
        title={t('brand.colors')}
        testId="design-brand-colors"
        actions={
          readOnly ? null : (
            <IconButton
              icon={PlusIcon}
              label={t('brand.addColor')}
              size="xs"
              onClick={() => void run('swatch.add', { name: t('brand.newColor', { count: design.swatches.length + 1 }), color: { rgb: FIRST[design.swatches.length % FIRST.length] } })}
              data-testid="design-add-color"
            />
          )
        }
      >
        {design.swatches.length ? design.swatches.map((swatch) => <SwatchRow key={swatch.id} swatch={swatch} />) : <p className="design-note">{t('brand.noColors')}</p>}
      </PanelSection>
      <PanelSection
        id="panel:styles"
        title={t('brand.styles')}
        testId="design-brand-styles"
        actions={readOnly ? null : <IconButton icon={PlusIcon} label={t('brand.addStyle')} size="xs" onClick={() => void run('style.add', { name: t('brand.newStyle', { count: design.textStyles.length + 1 }), fontSize: 48 })} data-testid="design-add-style" />}
      >
        {design.textStyles.length ? design.textStyles.map((style) => <StyleRow key={style.id} style={style} />) : <p className="design-note">{t('brand.noStyles')}</p>}
      </PanelSection>
    </>
  )
}

/** The name of something of the brand, and what is done with it. */
function Named({ id, name, of }: { id: string; name: string; of: 'swatch' | 'style' }) {
  const { run, readOnly, t } = useDesign()
  const [text, setText] = useState<string | null>(null)
  if (text !== null)
    return (
      <RenameField
        value={text}
        label={t('name')}
        maxLength={200}
        onChange={setText}
        onDone={(commit) => {
          setText(null)
          if (commit && text.trim() && text.trim() !== name) void run(`${of}.rename`, { id, name: text.trim() })
        }}
        testId="design-brand-rename"
      />
    )
  return (
    <>
      <span className="design-brand-name" onDoubleClick={() => readOnly || setText(name)}>
        {name}
      </span>
      {readOnly ? null : (
        <MenuButton label={name} align="end" trigger={({ open, toggle }) => <IconButton icon={EllipsisIcon} label={t('moreOf', { name })} size="xs" pressed={open} onClick={toggle} />}>
          <MenuItem label={t('rename')} onSelect={() => setText(name)} testId="design-brand-rename-row" />
          <MenuItem label={t('delete')} tone="danger" onSelect={() => void run('edit.delete', { ids: [id] })} testId="design-brand-delete" />
        </MenuButton>
      )}
    </>
  )
}

function SwatchRow({ swatch: { id, name, color } }: { swatch: Swatch }) {
  const hand = useHand()
  const [draft, setDraft] = useState<RGB | null>(null)
  const give = (rgb: RGB, final: boolean) => {
    setDraft(final ? null : rgb)
    hand.change([{ command: 'swatch.set', params: { id, color: { ...color, rgb: rgbToHex(rgb).toUpperCase() } } }], final)
  }
  return (
    <div className="design-brand-row" data-swatch={id}>
      <Popover>
        <PopoverTrigger asChild>
          <SwatchButton color={color.rgb} alpha={color.alpha ?? 1} aria-label={name} data-testid="design-brand-color" />
        </PopoverTrigger>
        <PopoverContent className="design-paint" align="start">
          <ColorPicker value={draft ?? parseHex(color.rgb) ?? [0, 0, 0]} onChange={give} testId="design-brand-picker" />
        </PopoverContent>
      </Popover>
      <Named id={id} name={name} of="swatch" />
    </div>
  )
}

function StyleRow({ style: { id, name, fontFamily, fontSize, fontWeight } }: { style: TextStyle }) {
  const { t } = useDesign()
  const hand = useHand()
  return (
    <div className="design-brand-row" data-style={id}>
      <Named id={id} name={name} of="style" />
      <span className="design-brand-look" title={[fontFamily, fontWeight].filter(Boolean).join(' · ')}>
        <NumberField label={t('text.size')} name={t('text.size')} value={fontSize ?? null} placeholder="–" min={1} max={5000} width={96} onChange={(value, final) => hand.change([{ command: 'style.set', params: { id, fontSize: value } }], final)} testId="design-style-size" />
      </span>
    </div>
  )
}
