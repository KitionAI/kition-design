import type { ExportOptions, Strings } from '@kition/base/editor'
import type { Design } from './design/model'
import type { Store } from './view/store'
import type { View } from './view/view'

/** The export dialog: what goes in the file, and what its fields are called. */
export function exportOptions(t: Strings, view: Store<View>, design: () => Design | null, chosen: boolean): ExportOptions {
  const pages = () => design()?.pages ?? []
  const at = () => Math.max(0, pages().findIndex(({ id }) => id === view.get().page))
  const several = (value: Record<string, unknown>, scope: string | undefined) => scope === 'all' && value.format !== 'pdf' && pages().length > 1
  return {
    scopes: [
      { id: 'page', label: t('export.page'), params: () => ({ pages: String(at() + 1) }) },
      { id: 'all', label: t('export.all'), params: () => ({ pages: `1-${Math.max(1, pages().length)}` }) },
      { id: 'selection', label: t('export.selection'), disabled: !chosen, params: () => ({ ids: [...view.get().selected] }) },
    ],
    defaultScope: 'page',
    formatLabels: { png: t('export.png'), jpg: t('export.jpg'), svg: t('export.svg'), pdf: t('export.pdf') },
    fields: { scale: { label: t('export.scale') }, quality: { label: t('export.quality') }, background: null, pages: null, ids: null, perObject: null },
    multipleFiles: several,
  }
}
