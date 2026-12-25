/**
 * The font family picker (upstream `typography/picker.rs`): a search field (focused, cleared on
 * open), then "Recent" (up to eight families used lately) and "All fonts", or the families matching
 * the search; each family drawn in its own font (`textPreview`), a check on the current one. Up and
 * Down move a highlight (from the current family), Enter picks it or the first match; hovering or
 * highlighting a family previews it on the canvas (`text.preview`), closing without a pick ends the
 * preview (`text.endPreview`).
 */
import { useEffect, useMemo, useRef, useState } from 'react'
import { useDesignKit, useQuery } from '../kit/hooks'
import { CheckIcon, SearchIcon } from '@kition/tessera/icons/react'
import { Button, ListBox, MenuSeparator, AnchoredPanel, TextInput } from '@kition/tessera/ui'
import { useKeyboardReturn } from '../kit/focus'

const RECENT_KEY = 'kition-design.recentFonts'
const ROW = 26
/** Rows sit 6 apart (the menu's item spacing): `rowPitch`. */
const PITCH = 32
const LIST_HEIGHT = 380
const previewScale = () => Math.min(3, Math.max(1, Math.round(window.devicePixelRatio || 1)))

export function recentFamilies(): string[] {
  try {
    const raw = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]') as unknown
    return Array.isArray(raw) ? raw.filter((f): f is string => typeof f === 'string') : []
  } catch {
    return []
  }
}

export function rememberFamily(family: string) {
  const next = [family, ...recentFamilies().filter((f) => f.toLowerCase() !== family.toLowerCase())].slice(0, 8)
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(next))
  } catch {
    // Storage off: the list lives for the page only.
  }
}

/** Family previews (`textPreview` PNGs), by family and colour, as object URLs. */
const previews = new Map<string, Promise<string | null>>()

export function useFamilyPreview(family: string, color: string, size = 13): string | null {
  const { invoke } = useDesignKit()
  const [url, setUrl] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    const key = `${family}\u0000${color}\u0000${size}`
    let answer = previews.get(key)
    if (!answer) {
      const scale = previewScale()
      answer = invoke<Uint8Array>('textPreview', JSON.stringify({ family, size, color, scale, maxWidth: 400, maxHeight: 24 }))
        .then((bytes) => URL.createObjectURL(new Blob([bytes as BlobPart], { type: 'image/png' })))
        .catch(() => {
          // The family's file may be on its way: the next row that shows it asks again.
          previews.delete(key)
          return null
        })
      previews.set(key, answer)
    }
    void answer.then((u) => {
      if (live) setUrl(u)
    })
    return () => {
      live = false
    }
  }, [color, family, invoke, size])
  return url
}

/** A family drawn in its own font (`textPreview`), a check before the current one; the hot row's text in the colour on the accent. */
function FamilyFace({ family, current, hot }: { family: string; current: boolean; hot: boolean }) {
  const ink = getComputedStyle(document.documentElement).getPropertyValue(hot ? '--design-accent-on' : '--design-text').trim() || '#1E1E1E'
  const url = useFamilyPreview(family, ink.length === 7 ? ink : '#1E1E1E')
  return (
    <>
      {current ? (
        <span className="design-font-check">
          <CheckIcon size={12} />
        </span>
      ) : null}
      {url ? (
        <img
          className="design-font-preview"
          src={url}
          alt={family}
          draggable={false}
          onLoad={(event) => {
            // The preview is drawn at the display's scale: shown at its size in CSS pixels.
            const img = event.currentTarget
            img.style.width = `${img.naturalWidth / previewScale()}px`
          }}
        />
      ) : (
        <span className="design-font-name">{family}</span>
      )}
    </>
  )
}

/**
 * The picker: the search keeps the keyboard; the list is Tessera's ListBox (virtual, "Recent" and
 * "All fonts" as groups, rows 26 tall 32 apart) whose active row the picker holds (the arrows
 * typed in the search move it, the pointer too); a click or Enter picks.
 */
export function FontPicker({ anchor, current, onPick, onPreview, onClose, onApplyVariable }: { anchor: Element; current: string | null; onPick: (family: string) => void; onPreview: (family: string) => void; onClose: () => void; onApplyVariable?: () => void }) {
  const { t } = useDesignKit()
  const [query, setQuery] = useState('')
  const [hi, setHi] = useState<string | null>(null)
  // The search field has the keyboard as the picker opens, once it shows (`initialFocus`); closed,
  // the keyboard goes back to what had it, else the editor.
  const search = useRef<HTMLInputElement>(null)
  useKeyboardReturn()
  const answer = useQuery<{ families: Array<{ family: string }> }>('fontFamilies')
  const all = useMemo(() => (answer?.families ?? []).map((f) => f.family), [answer])
  const q = query.trim().toLowerCase()
  const recent = useMemo(() => (q ? [] : recentFamilies().filter((f) => all.some((a) => a.toLowerCase() === f.toLowerCase()))), [all, q])
  const keys = useMemo(() => {
    const matches = all.filter((f) => !q || f.toLowerCase().includes(q))
    return [...recent.map((family) => ({ key: `recent:${family}`, family, group: 'recent' })), ...matches.map((family) => ({ key: `all:${family}`, family, group: recent.length ? 'all' : undefined }))]
  }, [all, q, recent])
  const familyOf = (key: string | null) => (key ? (keys.find((row) => row.key === key)?.family ?? null) : null)
  const isCurrent = (family: string) => current !== null && current.toLowerCase() === family.toLowerCase()

  const step = (by: number) => {
    const currentAt = keys.map((row, i) => (isCurrent(row.family) ? i : -1)).filter((i) => i >= 0).pop() ?? -1
    let from = hi !== null ? keys.findIndex((row) => row.key === hi) : currentAt
    if (from < 0) from = by > 0 ? -1 : keys.length
    const at = from + by
    if (at < 0 || at >= keys.length) return
    setHi(keys[at].key)
    onPreview(keys[at].family)
  }

  return (
    <AnchoredPanel open anchor={anchor} align="end" offset={0} width={Math.max(208, 240)} onClose={onClose} initialFocus={search} ownKeys className="design-popover design-font-picker" testId="design-font-picker" label={t('Font')}>
      {onApplyVariable ? (
        <>
          <Button size="2xs" variant="ghost" className="design-font-apply" onClick={onApplyVariable} data-testid="design-fontFamily-variable">
            {t('Apply variable')}
          </Button>
          <MenuSeparator />
        </>
      ) : null}
      <TextInput
        ref={search}
        size="2xs"
        className="design-text design-font-search"
        wrapperClassName="design-search design-font-search-box"
        prefix={<SearchIcon size={12} />}
        clearable
        placeholder={t('Search fonts')}
        aria-label={t('Search fonts')}
        value={query}
        spellCheck={false}
        data-testid="design-font-search"
        onChange={(event) => {
          setQuery(event.target.value)
          setHi(null)
        }}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault()
            step(event.key === 'ArrowDown' ? 1 : -1)
          } else if (event.key === 'Enter') {
            const pick = familyOf(hi) ?? keys[0]?.family
            if (pick) onPick(pick)
          } else return
          event.stopPropagation()
        }}
      />
      {keys.length === 0 ? (
        <div className="design-font-empty">{t('No fonts match')}</div>
      ) : (
        <ListBox
          label={t('Font')}
          className="design-font-list"
          style={{ maxHeight: LIST_HEIGHT }}
          rows={keys.map((row) => ({
            key: row.key,
            label: <FamilyFace family={row.family} current={isCurrent(row.family)} hot={hi === row.key} />,
            text: row.family,
            group: row.group,
            className: 'design-font-row',
            testId: `design-font-${row.family}`,
          }))}
          groups={recent.length ? [{ key: 'recent', label: t('Recent') }, { key: 'all', label: t('All fonts') }] : undefined}
          virtual
          rowHeight={ROW}
          rowPitch={PITCH}
          groupHeight={ROW}
          focus="list"
          keys={false}
          active={hi}
          selected={keys.filter((row) => isCurrent(row.family)).map((row) => row.key)}
          selectionFollowsFocus={false}
          onSelect={(_keys, { key }) => {
            const family = familyOf(key)
            if (family) onPick(family)
          }}
          onHover={(key) => {
            const family = familyOf(key)
            if (!key || !family) return
            setHi(key)
            onPreview(family)
          }}
          // The highlight shows once the arrows or the pointer move it (the list's own active row
          // starts on the current family).
          data={{ hot: hi !== null || undefined }}
          testId="design-font-list"
        />
      )}
    </AnchoredPanel>
  )
}
