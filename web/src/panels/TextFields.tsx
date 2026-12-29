/** The letters of the chosen texts, with every setting they have. */
import { PanelSection, Segmented } from '@kition/base/editor'
import { ComboInput } from '@kition/tessera/ui'
import { TextAlignCenterIcon, TextAlignEndIcon, TextAlignJustifyIcon, TextAlignStartIcon } from '@kition/tessera/icons/react'
import type { Detail } from '../design/details'
import { useHand, useDesign } from '../openDesign'
import { Choose, NumberOf, Row, alike, differ } from './fields'
import { useLetters } from './letters'
import { PaintField } from './PaintField'

export function TextFields({ details }: { details: readonly Detail[] }) {
  const { design, run, t } = useDesign()
  const hand = useHand()
  const { fonts, seen, give, pick, family, weight, weights, color, swatch } = useLetters(details)
  const [one] = details
  const styleOf = ({ textStyle }: Detail) => textStyle ?? ''

  return (
    <PanelSection id="panel:text" title={t('panel.text')} testId="design-text">
      {design.textStyles.length ? (
        <Choose
          label={t('text.style')}
          value={alike(details, styleOf) ?? null}
          mixed={differ(details, styleOf)}
          choices={[['', t('text.ownStyle')], ...design.textStyles.map(({ id, name }) => [id, name] as const)]}
          onChange={(textStyle) =>
            hand.change(
              // The style's own look comes to be seen: the text says nothing of it itself.
              details.map(({ id }) => ({ command: 'text.set', params: textStyle ? { id, textStyle, fontFamily: null, fontWeight: null, fontSize: null, color: null, letterSpacing: null, lineSpacing: null } : { id, textStyle: null } })),
              true,
            )
          }
          testId="design-text-style"
        />
      ) : null}
      <Row label={t('text.font')}>
        <ComboInput
          label={t('text.font')}
          value={family ?? ''}
          placeholder={t('mixed')}
          options={fonts.map(({ fontFamily, names }) => ({ value: fontFamily, label: names?.length ? `${fontFamily} · ${names[0]}` : fontFamily, keywords: names?.join(' ') ?? '' }))}
          onCommit={(fontFamily) => fontFamily && fontFamily !== family && give({ fontFamily }, true)}
          filter
          size="sm"
          width="100%"
          testId="design-font"
        />
      </Row>
      <Choose label={t('text.weight')} value={weight === undefined ? null : String(weight)} mixed={weight === undefined} choices={weights} onChange={(value) => give({ fontWeight: Number(value) }, true)} testId="design-weight" />
      <NumberOf label={t('text.size')} details={details} of={seen('fontSize')} min={1} max={5000} onSet={(fontSize, final) => give({ fontSize }, final)} testId="design-font-size" />
      <NumberOf
        label={t('text.lineSpacing')}
        details={details}
        of={({ drawn }) => drawn.lineSpacing}
        min={0.5}
        max={5}
        step={0.05}
        onSet={(lineSpacing, final) => hand.change(details.map(({ id }) => ({ command: 'text.set', params: { id, lineSpacing } })), final)}
        testId="design-line-spacing"
      />
      <NumberOf label={t('text.letterSpacing')} details={details} of={(detail) => Math.round((seen('letterSpacing')(detail) ?? 0) * 1000) / 10} min={-50} max={200} unit="%" onSet={(value, final) => give({ letterSpacing: value / 100 }, final)} testId="design-letter-spacing" />
      <PaintField label={t('text.color')} paint={color ? { color } : null} {...(swatch ? { swatch } : {})} mixed={differ(details, seen('color'))} onPick={pick} testId="design-text-color" />
      <Row label={t('text.align')}>
        <Segmented
          label={t('text.align')}
          value={alike(details, ({ drawn }) => drawn.align ?? 'left') ?? null}
          segments={[
            { value: 'left', icon: TextAlignStartIcon, label: t('text.left') },
            { value: 'center', icon: TextAlignCenterIcon, label: t('text.center') },
            { value: 'right', icon: TextAlignEndIcon, label: t('text.right') },
            { value: 'justify', icon: TextAlignJustifyIcon, label: t('text.justify') },
          ]}
          onChange={(align) => hand.change(details.map(({ id }) => ({ command: 'text.set', params: { id, align } })), true)}
          testId="design-align"
        />
      </Row>
      <Choose
        label={t('text.verticalAlign')}
        value={alike(details, ({ drawn }) => drawn.verticalAlign ?? 'top') ?? null}
        choices={[['top', t('text.top')], ['center', t('text.middle')], ['bottom', t('text.bottom')]]}
        onChange={(verticalAlign) => hand.change(details.map(({ id }) => ({ command: 'text.set', params: { id, verticalAlign } })), true)}
        testId="design-vertical-align"
      />
      {one && details.length === 1 && one.drawn.fontFamily ? (
        <button
          type="button"
          className="design-link"
          data-testid="design-save-style"
          onClick={() => {
            const { fontFamily, fontWeight, fontSize, letterSpacing, lineSpacing, color: ink } = one.drawn
            const looks = Object.entries({ fontFamily, fontWeight, fontSize, letterSpacing, lineSpacing }).filter(([, value]) => value !== undefined)
            const name = t('brand.newStyle', { count: design.textStyles.length + 1 })
            void run('edit.steps', {
              steps: [
                { command: 'style.add', params: { name, ...Object.fromEntries(looks), ...(one.colorSwatch ? { colorSwatch: one.colorSwatch } : ink ? { color: ink } : {}) } },
                { command: 'text.set', params: { id: one.id, textStyle: '$0', fontFamily: null, fontWeight: null, fontSize: null, color: null, letterSpacing: null, lineSpacing: null } },
              ],
            })
          }}
        >
          {t('text.saveStyle')}
        </button>
      ) : null}
    </PanelSection>
  )
}
