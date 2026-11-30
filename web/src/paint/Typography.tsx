/**
 * Typography (2.4, upstream `panels/typography.rs`, `typography/fields.rs`, `spacing.rs`): the
 * header (Text styles), the text style chip, the font family (searchable, previewed), style and
 * size rows, line height and letter spacing, paragraph spacing and resizing, alignment and the
 * Type settings popover, and text on a path. While characters of the edited text are selected,
 * character edits apply to them (`text.style`); otherwise to whole layers (`node.set`). Values
 * that differ show "Mixed".
 */
import { useCallback, useRef, useState } from 'react'
import { useDesignKit, useInspect, useInteraction, useQuery, type Interaction } from '../kit/hooks'
import { Button, IconButton, NumberField, Segmented, ContextMenu } from '@kition/tessera/ui'
import { committed, fieldActions, fieldProps, iconLead, menuRows, Row, SectionHeader, Separator, type FieldDrag, type MenuEntry, tipped } from '../ui'
import { dispatchUiRequests } from '../kit/requests'
import { type SelectionData, textRange } from './data'
import { FontPicker, rememberFamily } from './FontPicker'
import { StyleChip, openStyles } from './shared'
import { parseLetterSpacing, parseLineHeight, spacingLabel, trimNum } from './spacing'
import { TypeSettings } from './TypeSettings'
import { menuReturn } from '../kit/focus'
import { ChevronDownIcon, EllipsisIcon, FlipVerticalIcon, FoldHorizontalIcon, LayoutArrowDownIcon, LetterSpacingIcon, LineHeightIcon, ParagraphSpacingIcon, PenToolIcon, SizeFixedIcon, StylesIcon, TextAlignBottomIcon, TextAlignCenterIcon, TextAlignEndIcon, TextAlignJustifyIcon, TextAlignMiddleIcon, TextAlignStartIcon, TextAlignTopIcon, UnlinkIcon, VariableIcon, type IconComponent } from '@kition/tessera/icons/react'

const SIZES = [10, 11, 12, 13, 14, 16, 20, 24, 32, 36, 40, 48, 64, 96, 128]

/** The character styles the panel shows: the edited range's or single layer's runs, else each layer's own. */
export function textStyles(data: SelectionData, ids: number[]): Array<Record<string, unknown>> {
  if (data.text && ids.includes(data.text.id) && data.text.runs.length) {
    const r = data.text.range
    const runs = r ? data.text.runs.filter((x) => x.start < r[1] && x.end > r[0]) : data.text.runs
    if (runs.length) return runs.map((x) => x.style)
  }
  return data.nodes.filter((n) => ids.includes(n.id)).map((n) => n as Record<string, unknown>)
}

/** The value every style shares (`uniform`), or null when they differ. */
export function uniform<T>(styles: Array<Record<string, unknown>>, of: (s: Record<string, unknown>) => T): T | null {
  if (!styles.length) return null
  const first = JSON.stringify(of(styles[0]))
  return styles.every((s) => JSON.stringify(of(s)) === first) ? of(styles[0]) : null
}


/** Writes character props to the selected characters, else to whole layers; previews and scrubs. */
export function useTextWriter(ids: number[]) {
  const { run, inspect } = useDesignKit()
  const range = textRange(inspect)
  const commit = useCallback(
    (props: Record<string, unknown>) => {
      if (range && ids.includes(range.id)) return run('text.style', { id: range.id, start: range.start, end: range.end, ...props })
      return run('node.set', { ids, props })
    },
    [ids, range, run],
  )
  const params = useCallback((props: Record<string, unknown>) => (range && ids.includes(range.id) ? { id: range.id, start: range.start, end: range.end, ...props } : { ids, ...props }), [ids, range])
  const preview = useCallback((props: Record<string, unknown>) => void run('text.preview', { command: 'text.style', params: params(props) }), [params, run])
  const endPreview = useCallback(() => void run('text.endPreview', {}), [run])
  return { commit, preview, endPreview, range, params }
}

/** A typography field's scrub: live `node.set` in one interaction ("Font size", …). */
function useTextScrub(ids: number[], label: string, make: (v: number) => Record<string, unknown>): FieldDrag {
  const interaction = useInteraction()
  const { t } = useDesignKit()
  const writer = useTextWriter(ids)
  const active = useRef<Interaction | null>(null)
  const latest = useRef({ make, writer })
  latest.current = { make, writer }
  return {
    begin: () => {
      // While text is edited its editing session already groups undo.
      active.current = latest.current.writer.range ? null : interaction(t(label))
    },
    move: (v) => {
      const props = latest.current.make(v)
      if (active.current) active.current.update('node.set', { ids, props })
      else void latest.current.writer.commit(props)
    },
    end: (cancelled) => {
      const i = active.current
      active.current = null
      void (cancelled ? i?.cancel() : i?.commit())
    },
  }
}

export function TypographySection({ data }: { data: SelectionData }) {
  const { t } = useDesignKit()
  const ids = data.nodes.filter((n) => n.type === 'TEXT').map((n) => n.id)
  const styles = textStyles(data, ids)
  const writer = useTextWriter(ids)
  const linked = data.nodes.filter((n) => ids.includes(n.id)).map((n) => (n.styles as Record<string, string> | undefined)?.text ?? null)
  const allLinked = linked.length > 0 && linked.every((s) => s !== null && s === linked[0])
  if (!ids.length) return null
  return (
    <div data-testid="design-typography-section">
      <SectionHeader
        title={t('Typography')}
        testId="design-typography-header"
        actions={[
          {
            icon: VariableIcon,
            label: t('Apply variable to text'),
            // The variable picker (the left panel's package) answers `variablePicker.open`.
            onClick: () => {
              const r = document.querySelector('[data-testid="design-text-variable"]')?.getBoundingClientRect()
              dispatchUiRequests([{ kind: 'variablePicker.open', data: { target: { bind: { ids, field: 'characters' } }, kind: 'string', x: r ? r.right - 240 : 200, y: r ? r.bottom + 4 : 200 } }])
            },
            testId: 'design-text-variable',
          },
          { icon: StylesIcon, label: t('Text styles'), onClick: () => openStyles(ids, 'text', 'design-text-styles'), testId: 'design-text-styles' },
        ]}
      />
      <StyleChip ids={ids} slot="text" nodes={data.nodes.filter((n) => ids.includes(n.id))} testId="design-text-style" />
      {!allLinked ? <FontRows ids={ids} styles={styles} writer={writer} /> : null}
      <ParagraphRows data={data} ids={ids} styles={styles} writer={writer} />
      <PathRow data={data} ids={ids} />
      <Separator />
    </div>
  )
}

function FontRows({ ids, styles, writer }: { ids: number[]; styles: Array<Record<string, unknown>>; writer: ReturnType<typeof useTextWriter> }) {
  const { t } = useDesignKit()
  const family = uniform(styles, (s) => String(s.fontFamily ?? ''))
  const style = uniform(styles, (s) => String(s.fontStyle ?? ''))
  const size = uniform(styles, (s) => Number(s.fontSize ?? 0))
  const lineHeight = uniform(styles, (s) => spacingLabel(s.lineHeight))
  const letterSpacing = uniform(styles, (s) => spacingLabel(s.letterSpacing))
  const [picker, setPicker] = useState<Element | null>(null)
  const [styleMenu, setStyleMenu] = useState<Element | null>(null)
  const [sizeMenu, setSizeMenu] = useState<Element | null>(null)
  const fontInfo = useQuery<{ styles: string[]; found: boolean }>('font', { family: family ?? '' }, { skip: !family || !styleMenu })
  const sizeScrub = useTextScrub(ids, 'Font size', (v) => ({ fontSize: Math.min(5000, Math.max(1, v)) }))
  // A number in the field's unit: a percent stays a percent; a mixed letter spacing is a percent.
  const lineHeightIn = (v: number) => (lineHeight?.endsWith('%') ? `${trimNum(Math.max(0, v))}%` : Math.max(0, v))
  const letterSpacingIn = (v: number) => (letterSpacing === null || letterSpacing.endsWith('%') ? `${trimNum(v)}%` : v)
  const lineHeightScrub = useTextScrub(ids, 'Line height', (v) => ({ lineHeight: lineHeightIn(v) }))
  const letterSpacingScrub = useTextScrub(ids, 'Letter spacing', (v) => ({ letterSpacing: letterSpacingIn(v) }))
  const previewed = useRef(false)
  const preview = (props: Record<string, unknown>) => {
    previewed.current = true
    writer.preview(props)
  }
  const endPreview = () => {
    if (previewed.current) writer.endPreview()
    previewed.current = false
  }

  /** "Apply variable" atop the family and style menus (not for a selected range): binds the field to a string variable. */
  const applyVariable = (field: 'fontFamily' | 'fontStyle', anchor: Element | null): MenuEntry[] =>
    writer.range
      ? []
      : [
          {
            label: t('Apply variable'),
            onSelect: () => {
              const r = anchor?.getBoundingClientRect()
              dispatchUiRequests([{ kind: 'variablePicker.open', data: { target: { bind: { ids, field } }, kind: 'string', x: r?.left ?? 200, y: r?.bottom ?? 200 } }])
            },
            testId: `design-${field}-variable`,
          },
          { type: 'separator' },
        ]
  const styleList: MenuEntry[] =
    family === null
      ? [{ type: 'custom', render: () => <div className="design-paint-menu-note">{t('Pick one font family first')}</div> }]
      : fontInfo && fontInfo.styles.length === 0
        ? [{ type: 'custom', render: () => <div className="design-paint-menu-note">{t('Font not installed')}</div> }]
        : (fontInfo?.styles ?? []).map((s) => ({
            label: s,
            checked: s === style,
            onHover: () => preview({ fontStyle: s }),
            onSelect: () => {
              previewed.current = false
              void writer.commit({ fontStyle: s })
            },
            testId: `design-font-style-${s}`,
          }))
  const styleItems: MenuEntry[] = [...applyVariable('fontStyle', styleMenu), ...styleList]

  return (
    <>
      <Row>
        <Button size="2xs" className="design-dropdown" style={{ width: '100%' }} aria-haspopup="listbox" aria-expanded={Boolean(picker)} aria-label={t('Font family')} data-mixed={family === null || undefined} data-testid="design-font-family" onClick={(event) => setPicker(picker ? null : event.currentTarget)}>
          <span className="design-dropdown-label">{family ?? t('Mixed')}</span>
          <ChevronDownIcon size={12} className="design-chevron" />
        </Button>
      </Row>
      {picker ? (
        <FontPicker
          anchor={picker}
          current={family}
          onPreview={(f) => preview({ fontFamily: f })}
          onApplyVariable={
            writer.range
              ? undefined
              : () => {
                  const item = applyVariable('fontFamily', picker)[0]
                  setPicker(null)
                  if (item && 'onSelect' in item) item.onSelect()
                }
          }
          onPick={(f) => {
            previewed.current = false
            rememberFamily(f)
            void writer.commit({ fontFamily: f })
            setPicker(null)
          }}
          onClose={() => {
            endPreview()
            setPicker(null)
          }}
        />
      ) : null}
      <Row>
        <Button size="2xs" className="design-dropdown" style={{ width: 'calc((100% - 8px) / 2)' }} aria-haspopup="menu" aria-expanded={Boolean(styleMenu)} aria-label={t('Font style')} data-mixed={style === null || undefined} data-testid="design-font-style" onClick={(event) => setStyleMenu(styleMenu ? null : event.currentTarget)}>
          <span className="design-dropdown-label">{style ?? t('Mixed')}</span>
          <ChevronDownIcon size={12} className="design-chevron" />
        </Button>
        <span className="design-font-size">
          <NumberField
            {...fieldProps(size)}
            label={t('Font size')}
            lead={false}
            mixed={size === null}
            min={1}
            max={5000}
            width="100%"
            {...fieldActions((edit) => void writer.commit({ fontSize: Math.min(5000, Math.max(1, edit.kind === 'set' ? edit.value : edit.apply(size ?? 0))) }), sizeScrub)}
            testId="design-font-size"
          />
          <IconButton size="3xs" icon={ChevronDownIcon} label={t("Font size")} data-tip={t("Font size")} onClick={() => setSizeMenu(document.querySelector('[data-testid="design-font-size-menu-button"]'))} data-testid="design-font-size-menu-button" tooltip="none" />
        </span>
      </Row>
      {styleMenu ? (
        <ContextMenu
          anchor={styleMenu}
          minWidth={200}
          maxHeight={320}
          portal
          returnFocus={menuReturn}
          onClose={() => {
            endPreview()
            setStyleMenu(null)
          }}
          testId="design-font-style-menu"
        >
          {menuRows(styleItems)}
        </ContextMenu>
      ) : null}
      {sizeMenu ? (
        <ContextMenu
          anchor={sizeMenu}
          align="end"
          minWidth={90}
          maxHeight={360}
          portal
          returnFocus={menuReturn}
          onClose={() => setSizeMenu(null)}
          testId="design-font-size-menu"
        >
          {menuRows(SIZES.map((s) => ({ label: String(s), checked: s === size, onSelect: () => void writer.commit({ fontSize: s }), testId: `design-font-size-${s}` })))}
        </ContextMenu>
      ) : null}
      <Row>
        <SpacingField
          glyph="lineHeight"
          tip={t('Line height')}
          value={lineHeight}
          read={(text) => parseLineHeight(text, lineHeight)}
          unit={lineHeightIn}
          onCommit={(v) => void writer.commit({ lineHeight: v })}
          scrub={lineHeightScrub}
          testId="design-line-height"
        />
        <SpacingField
          glyph="letterSpacing"
          tip={t('Letter spacing')}
          value={letterSpacing}
          read={(text) => parseLetterSpacing(text, letterSpacing)}
          unit={letterSpacingIn}
          onCommit={(v) => void writer.commit({ letterSpacing: v })}
          scrub={letterSpacingScrub}
          testId="design-letter-spacing"
        />
      </Row>
    </>
  )
}

/** The lead icons of the spacing fields (upstream `paint_lead`). */
const SPACING_ICON: Record<'lineHeight' | 'letterSpacing' | 'paragraphSpacing', IconComponent> = { lineHeight: LineHeightIcon, letterSpacing: LetterSpacingIcon, paragraphSpacing: ParagraphSpacingIcon }

/**
 * A spacing field (`spacing.rs`): Tessera's NumberField with the glyph lead, showing `Auto`, `150%`,
 * `24` or Mixed. `read` is Design's parser of what is typed (`Auto`, `24`, `150%`, `24px`, field
 * math, a bare number in the current unit); `unit` writes a number in the field's unit. A typed
 * number in that unit, an arrow and a scrub of the lead (one step a pixel, Shift ten, Alt a tenth)
 * go through the field's value; a word or another unit (`auto`, `150%` on a pixel value) through
 * `onTextEntry`. Auto and Mixed show their word and do not scrub or step (no number to start from).
 * The style editor's line height and letter spacing are the same fields.
 */
export function SpacingField({ glyph, tip, value, read, unit, onCommit, scrub, width = 'calc((100% - 8px) / 2)', testId }: { glyph: 'lineHeight' | 'letterSpacing' | 'paragraphSpacing'; tip: string; value: string | null; read: (text: string) => string | number | null; unit: (value: number) => string | number; onCommit: (value: string | number) => void; scrub?: FieldDrag; width?: number | string; testId?: string }) {
  const { t } = useDesignKit()
  const auto = value === 'Auto'
  const parsed = value === null || auto ? Number.NaN : Number.parseFloat(value)
  const number = Number.isFinite(parsed) ? parsed : null
  const percent = value?.endsWith('%') ?? false
  const { onChange, onCancel } = fieldActions((edit) => edit.kind === 'set' && onCommit(unit(edit.value)), scrub)
  return (
    <NumberField
      {...fieldProps(number, { suffix: percent ? '%' : '' })}
      {...iconLead(SPACING_ICON[glyph], tip)}
      // Design's parser reads every entry (its field math takes `+5`, `*2` too): a number in the
      // field's unit is the value; anything else goes to `onTextEntry`.
      relative={false}
      parse={(text) => {
        const entry = read(text)
        const n = typeof entry === 'number' ? entry : typeof entry === 'string' && entry.endsWith('%') ? Number.parseFloat(entry) : Number.NaN
        return Number.isFinite(n) && unit(n) === entry ? n : null
      }}
      onTextEntry={(text) => {
        const entry = read(text)
        if (entry === null) return false
        onCommit(entry)
        return true
      }}
      valueText={auto ? t('Auto') : undefined}
      mixed={value === null}
      width={width}
      onChange={onChange}
      onCancel={onCancel}
      testId={testId}
    />
  )
}

function ParagraphRows({ data, ids, styles, writer }: { data: SelectionData; ids: number[]; styles: Array<Record<string, unknown>>; writer: ReturnType<typeof useTextWriter> }) {
  const { t, run } = useDesignKit()
  const nodes = data.nodes.filter((n) => ids.includes(n.id))
  const resize = uniform(nodes, (n) => String(n.textAutoResize ?? 'none'))
  const align = uniform(nodes, (n) => String(n.textAlign ?? 'left'))
  // The engine names the middle `middle` (older answers: `center`).
  const alignV = uniform(nodes, (n) => (n.textAlignVertical === 'center' ? 'middle' : String(n.textAlignVertical ?? 'top')))
  const ps = uniform(nodes, (n) => Number(n.paragraphSpacing ?? 0))
  const [settings, setSettings] = useState<Element | null>(null)
  const set = (props: Record<string, unknown>) => void run('node.set', { ids, props })
  const psScrub = useTextScrub(ids, 'Paragraph spacing', (v) => ({ paragraphSpacing: Math.min(10000, Math.max(0, v)) }))
  return (
    <>
      <Row>
        <SpacingField
          glyph="paragraphSpacing"
          tip={t('Paragraph spacing')}
          value={ps === null ? null : trimNum(ps)}
          read={(text) => {
            const v = Number.parseFloat(text)
            return Number.isFinite(v) ? Math.min(10000, Math.max(0, v)) : null
          }}
          unit={(v) => Math.min(10000, Math.max(0, v))}
          onCommit={(v) => set({ paragraphSpacing: v })}
          scrub={psScrub}
          testId="design-paragraph-spacing"
        />
        <Segmented size="2xs" tooltip="none" className="design-segmented" label={t('Resizing')}
          value={resize}
          cellWidth={25}
          segments={tipped([
            { value: 'widthAndHeight', label: t('Auto width'), icon: FoldHorizontalIcon },
            { value: 'height', label: t('Auto height'), icon: LayoutArrowDownIcon },
            { value: 'none', label: t('Fixed size'), icon: SizeFixedIcon },
            { value: 'truncate', label: t('Truncate text'), icon: EllipsisIcon },
          ])}
          onChange={(textAutoResize) => set({ textAutoResize })}
          testId="design-text-resize" groupTestId="design-text-resize"
        />
      </Row>
      <Row>
        <Segmented size="2xs" tooltip="none" className="design-segmented" label={t('Alignment')}
          value={align}
          segments={tipped([
            { value: 'left', label: t('Align left'), icon: TextAlignStartIcon },
            { value: 'center', label: t('Align center'), icon: TextAlignCenterIcon },
            { value: 'right', label: t('Align right'), icon: TextAlignEndIcon },
            { value: 'justified', label: t('Justify'), icon: TextAlignJustifyIcon },
          ])}
          onChange={(textAlign) => set({ textAlign })}
          testId="design-text-align" groupTestId="design-text-align"
        />
        <Segmented size="2xs" tooltip="none" className="design-segmented" label={t('Alignment')}
          value={alignV}
          segments={tipped([
            { value: 'top', label: t('Align top'), icon: TextAlignTopIcon },
            { value: 'middle', label: t('Align middle'), icon: TextAlignMiddleIcon },
            { value: 'bottom', label: t('Align bottom'), icon: TextAlignBottomIcon },
          ])}
          onChange={(textAlignVertical) => set({ textAlignVertical })}
          testId="design-text-align-v" groupTestId="design-text-align-v"
        />
        <IconButton size="2xs" icon={EllipsisIcon} label={t('Type settings')} data-tip={t('Type settings')} pressed={Boolean(settings)} onClick={() => setSettings(settings ? null : document.querySelector('[data-testid="design-type-settings-button"]'))} data-testid="design-type-settings-button" tooltip="none" />
      </Row>
      {settings ? <TypeSettings anchor={settings} data={data} ids={ids} styles={styles} writer={writer} onClose={() => setSettings(null)} /> : null}
    </>
  )
}

function PathRow({ data, ids }: { data: SelectionData; ids: number[] }) {
  const { t, run } = useDesignKit()
  const nodes = data.nodes.filter((n) => ids.includes(n.id))
  const paths = nodes.map((n) => n.textPath as { start?: number; startOffset?: number; flip?: boolean } | undefined)
  if (paths.some((p) => !p)) {
    const other = data.nodes.find((n) => !ids.includes(n.id))
    if (ids.length === 1 && data.ids.length === 2 && other && ['VECTOR', 'LINE', 'ELLIPSE', 'RECTANGLE', 'POLYGON', 'STAR', 'BOOLEAN_OPERATION'].includes(other.type)) {
      return (
        <Row>
          <Button size="2xs" onClick={() => void run('text.onPath', { ids: data.ids })} data-testid="design-text-on-path">
            {t('Put text on path')}
          </Button>
        </Row>
      )
    }
    return null
  }
  const starts = paths.map((p) => Number(p?.start ?? p?.startOffset ?? 0))
  const start = starts.every((s) => s === starts[0]) ? starts[0] : null
  const flip = paths.every((p) => p?.flip === true)
  return (
    <Row>
      <NumberField {...fieldProps(start === null ? null : Math.round(start * 100), { suffix: '%' })} {...iconLead(PenToolIcon, t('Start on path'))} mixed={start === null} width={96} onChange={committed((value) => void run('text.pathOptions', { ids, start: value / 100 }))} />
      <IconButton size="2xs" icon={FlipVerticalIcon} label={t('Flip text to the other side')} data-tip={t('Flip text to the other side')} pressed={flip} onClick={() => void run('text.pathOptions', { ids, flip: !flip })} tooltip="none" />
      <IconButton size="2xs" icon={UnlinkIcon} label={t('Remove text from path')} data-tip={t('Remove text from path')} onClick={() => void run('text.removeFromPath', { ids })} tooltip="none" />
    </Row>
  )
}
