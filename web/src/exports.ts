import type { ExportOptions, Strings } from '@kition/base/editor'
import { pageOf, type Design } from './design/model'
import { scaleOf } from './design/sizes'
import type { Store } from './view/store'
import type { View } from './view/view'

/** The export dialog: what goes in the file, and what its fields are called. */
export function exportOptions(t: Strings, view: Store<View>, design: () => Design | null, chosen: boolean): ExportOptions {
  const pages = () => design()?.pages ?? []
  const at = () => Math.max(0, pages().findIndex(({ id }) => id === view.get().page))
  const several = (value: Record<string, unknown>, scope: string | undefined) => scope === 'all' && value.format !== 'pdf' && pages().length > 1
  // A page for paper is small in points: a picture of it needs more of them to be printed.
  const now = design()
  const page = now && (pageOf(now, view.get().page) ?? now.pages[0])
  const scale = page ? scaleOf(page.size) : null
  return {
    ...(scale ? { formatDefaults: { png: { scale }, jpg: { scale } } } : {}),
    scopes: [
      { id: 'page', label: t('export.page'), params: () => ({ pages: String(at() + 1) }) },
      // A logo is put on other things: the page's own color stays behind.
      { id: 'cutout', label: t('export.cutout'), formats: ['png', 'svg'], params: () => ({ pages: String(at() + 1), background: 'transparent' }) },
      { id: 'all', label: t('export.all'), params: () => ({ pages: `1-${Math.max(1, pages().length)}` }) },
      { id: 'selection', label: t('export.selection'), disabled: !chosen, params: () => ({ ids: [...view.get().selected] }) },
    ],
    defaultScope: 'page',
    formatLabels: { png: t('export.png'), jpg: t('export.jpg'), svg: t('export.svg'), pdf: t('export.pdf') },
    fields: { scale: { label: t('export.scale') }, quality: { label: t('export.quality') }, background: null, pages: null, ids: null, perObject: null },
    multipleFiles: several,
  }
}
