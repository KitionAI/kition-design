/**
 * The Design tab with nothing selected (2.3 "Page section", upstream `panels/right.rs`
 * `page_section`): the page's background, the file's colour profile, Local variables, Local
 * styles, and the page's Export.
 */
import { useRef } from 'react'
import { dispatchUiRequests } from '../kit/requests'
import { useDesignKit, useInspect, useQuery } from '../kit/hooks'
import { MenuSelect, SwatchButton, TextInput } from '@kition/tessera/ui'
import { DROPDOWN, SectionHeader, Separator } from '../ui'
import { ActionField, Line } from './fields'
import { LocalStyles } from '../left/StylePicker'
import { PageExport } from './Export'
import { type SelectionAnswer } from './model'
import { colorJson, fromHexOrName, type KdmColor, parseCss, readColor, toHex, withAlpha } from '../paint/color'
import { StylesIcon } from '@kition/tessera/icons/react'
import { fieldDone } from '../kit/focus'

const PROFILES = [
  ['srgb', 'sRGB'],
  ['displayP3', 'Display P3'],
] as const

/** A typed page colour: hex (`#` optional) or a CSS colour name, as the colour object `page.setBackground` takes. */
function pageColor(text: string): KdmColor | null {
  const c = fromHexOrName(text) ?? parseCss(text)
  return c ? colorJson(withAlpha(c, 1)) : null
}

type Style = { id: string; name: string; kind: string }

export function PageSection({ answer }: { answer: SelectionAnswer | null }) {
  const { t, run } = useDesignKit()
  const inspect = useInspect()
  const styles = useQuery<Style[]>('styles') ?? []
  const swatch = useRef<HTMLButtonElement>(null)
  const page = answer?.page
  const background = toHex(readColor(page?.background ?? inspect.background) ?? { r: 0xf5 / 255, g: 0xf5 / 255, b: 0xf5 / 255, a: 1 })
  const profile = page?.colorProfile ?? inspect.colorProfile ?? 'srgb'
  const variables = page?.localVariables ?? 0
  const pageName = inspect.pages.find((p) => p.id === inspect.page)?.name ?? t('Page')
  return (
    <div data-testid="design-design-panel" data-selection="none">
      <SectionHeader title={t('Page')} />
      <Line testId="design-design-page">
        <SwatchButton
          ref={swatch}
          size="4xs"
          className="design-d-page-swatch"
          color={`#${background}`}
          aria-label={t('Background')}
          onClick={() => {
            const rect = swatch.current?.getBoundingClientRect()
            dispatchUiRequests([{ kind: 'picker.open', data: { target: 'pageBackground', color: `#${background}`, anchor: rect ? { x: rect.x, y: rect.y, width: rect.width, height: rect.height } : null } }])
          }}
          data-testid="design-design-page-swatch"
        />
        <TextInput
          size="2xs"
          value={background}
          width={96}
          aria-label={t('Background')}
          onCommit={(text) => {
            const color = pageColor(text)
            if (color) void run('page.setBackground', { color })
          }}
          data-testid="design-design-page-background"
          mode="property"
          onDone={fieldDone}
        />
        <span className="design-d-label">100 %</span>
      </Line>
      <Separator />
      <SectionHeader title={t('Color profile')} />
      <Line>
        <MenuSelect
          {...DROPDOWN}
          checks={false}
          value={profile}
          placeholder={profile}
          options={PROFILES.map(([id, label]) => ({ value: id, label }))}
          width={140}
          label={t('Color profile')}
          onChange={(id) => dispatchUiRequests([{ kind: 'dialog.colorProfile', data: { profile: id } }])}
          testId="design-design-profile"
        />
      </Line>
      <Separator />
      <SectionHeader title={t('Local variables')} dim={variables === 0} />
      <Line>
        <ActionField label={t('Open variables ({count})', { count: variables })} icon={StylesIcon} width={200} onClick={() => dispatchUiRequests([{ kind: 'variables', data: {} }])} testId="design-design-open-variables" />
      </Line>
      <Separator />
      <SectionHeader title={t('Local styles')} dim={styles.length === 0} />
      <LocalStyles />
      <Separator />
      <PageExport page={inspect.page} name={pageName} />
    </div>
  )
}
