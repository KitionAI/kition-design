/**
 * The editor's text. Labels are the editor's English text (the key of its catalogs in
 * `i18n/*.toml`); `t('Design')` translates one through the catalog of the host's locale.
 * Keys this editor adds itself (and kit-editor's frame keys) live in `CATALOGS`; English labels
 * the catalogs lack are translated by `PHRASES`.
 */
import { KIT_UI_CATALOGS, catalogNames, type Catalog, type Phrases } from '@kition/sdk/editor'

/** The editor's own strings (`en-US` is required; others fall back to it). */
const enUS: Catalog = {
  'kit.opening': 'Opening…',
  'stub.left': 'Left panel',
  'stub.design': 'Design panel',
  'stub.prototype': 'Prototype panel',
  'stub.dev': 'Dev Mode panel',
  'view.only': 'View only',
  'view.onlyTip': 'This file is read-only here',
  'export.xml': 'XML (Android Vector Drawable)',
  'export.fig': '.fig (experimental)',
  'export.mp4': 'MP4 (prototype)',
  'export.duration': 'Duration (ms)',
  'export.sourceAudio': 'Include original sound',
  'export.fps': 'Frames per second',
  'export.prototype': 'Prototype start',
  'export.selectedFrame': 'Start at selected frame',
  'interaction.padding': 'Padding',
  'interaction.gap': 'Gap',
  'region.toolbar': 'Toolbar',
  'region.layers': 'Layers',
  'region.canvas': 'Canvas',
  'region.properties': 'Properties',
  'panel.resize': 'Resize panel',
  'lease.held': '{name} is editing this',
  'lease.heldSomeone': 'Someone else is editing this',
  'lease.unreachable': 'The other editors cannot be reached: this cannot be changed until the connection is back',
  'lease.planFailed': 'This change cannot be coordinated with the other editors, so it was not made',
  'lease.removed': 'The layer you were editing was removed',
}

const zhCN: Catalog = {
  'kit.opening': '正在打开…',
  'stub.left': '左侧面板',
  'stub.design': '设计面板',
  'stub.prototype': '原型面板',
  'stub.dev': '开发模式面板',
  'view.only': '仅查看',
  'view.onlyTip': '此文件在这里是只读的',
  'export.xml': 'XML（Android 矢量图形）',
  'export.fig': '.fig（实验性）',
  'export.mp4': 'MP4（原型）',
  'export.duration': '时长（毫秒）',
  'export.sourceAudio': '保留原声',
  'export.fps': '帧率',
  'export.prototype': '从原型起点开始',
  'export.selectedFrame': '从选中画框开始',
  'interaction.padding': '内边距',
  'interaction.gap': '间距',
  'region.toolbar': '工具栏',
  'region.layers': '图层',
  'region.canvas': '画布',
  'region.properties': '属性',
  'panel.resize': '调整面板大小',
  'lease.held': '{name} 正在编辑此内容',
  'lease.heldSomeone': '其他人正在编辑此内容',
  'lease.unreachable': '无法连接其他编辑者：连接恢复前不能修改此内容',
  'lease.planFailed': '此修改无法与其他编辑者协调，因此没有执行',
  'lease.removed': '你正在编辑的图层已被删除',
  // Tessera's own keys, drawn by its components here (kit-editor's frame shows Tessera's English
  // for a key this catalog lacks): NumberField's and MenuSelect's mixed value, the menu filter's
  // placeholder and empty result, a toast's and a dialog's close button, a dialog's fold button,
  // a bound number field's detach button, a tree row's open and close toggle, a list's rename
  // field and a search field's clear button.
  numberFieldMixed: '混合',
  numberFieldDetach: '分离变量',
  menuSelectMixed: '混合',
  menuFilter: '搜索',
  noMatches: '没有匹配项',
  close: '关闭',
  dialogCollapse: '折叠',
  dialogExpand: '展开',
  listExpand: '展开 {label}',
  listCollapse: '折叠 {label}',
  listRename: '重命名',
  inputClear: '清除',
}

export const CATALOGS: Record<string, Catalog> = { 'en-US': enUS, 'zh-CN': zhCN }

/** Translations of English labels the catalogs lack, by locale. */
export const PHRASES: Record<string, Record<string, string>> = {
  'zh-CN': {
    'Help and resources': '帮助和资源',
    'Present or preview': '演示或预览',
    'People in this file': '此文件中的人员',
    Draw: '绘制',
    Inspect: '检查',
    'Saved versions are kept by the app that opened this file, and this one keeps none. Save a copy of the file to keep a version of it.': '保存的版本由打开此文件的应用保留，而这个应用不保留版本。要保留此文件的某个版本，请保存一份副本。',
    'This version is no longer kept': '此版本已不再保留',
    'The title or description is too long': '标题或描述过长',
    'This file is read-only here': '此文件在这里是只读的',
    'Someone changed this version meanwhile: try again': '有人同时修改了此版本：请重试',
    'This host keeps no saved versions': '此应用不保留保存的版本',
    'The design was saved, but no version of it was kept': '设计已保存，但没有保留它的版本',
    'Show older versions': '显示更早的版本',
    'Untitled version': '未命名版本',
    'Saved version': '保存的版本',
    'Version {n}': '版本 {n}',
    'X position': 'X 位置',
    Duration: '时长',
    'Individual padding': '独立内边距',
    'Stroke alignment': '描边对齐',
    'Y position': 'Y 位置',
    'Paint type': '填充类型',
    'Horizontal resizing': '水平调整大小',
    'Vertical resizing': '垂直调整大小',
    'Horizontal constraint': '水平约束',
    'Vertical constraint': '垂直约束',
    // Accessible names of dropdowns whose button shows only the value.
    'Font family': '字体系列',
    Category: '类别',
    Unit: '单位',
    Easing: '缓动',
    'Search pages': '搜索页面',
    'Color model': '颜色模型',
    // Labels the zh-Hans catalog lacks, found on the zh-CN page (the Actions palette's
    // commands, Version history's button).
    'Save version': '保存版本',
    'Include hidden layers': '包括隐藏的图层',
    'Include object bounds': '包括对象边界',
    'Reset panel widths': '重置面板宽度',
    'Missing fonts…': '缺失的字体…',
    'Hide when publishing': '发布时隐藏',
  },
}

/** A catalog entry: a string, or plural forms (`{ one, other }`). */
type Entry = string | Record<string, string>

/** One TOML catalog: `section` → key → entry. Only what the catalogs use is read. */
export type TomlCatalog = Map<string, Map<string, Entry>>

const unescape = (text: string) =>
  text.replace(/\\(u[0-9a-fA-F]{4}|U[0-9a-fA-F]{8}|.)/g, (_, code: string) => {
    if (code[0] === 'u' || code[0] === 'U') return String.fromCodePoint(parseInt(code.slice(1), 16))
    return code === 'n' ? '\n' : code === 't' ? '\t' : code
  })

const QUOTED = /"((?:[^"\\]|\\.)*)"/y

/** Parses the subset of TOML the catalogs are written in: sections, quoted keys, strings, and `{ one = "…", other = "…" }`. */
export function parseCatalog(text: string): TomlCatalog {
  const out: TomlCatalog = new Map()
  let section = new Map<string, Entry>()
  out.set('', section)
  for (const raw of text.split('\n')) {
    const line = raw.trim()
    if (!line || line.startsWith('#')) continue
    const header = /^\[([^\]]+)\]$/.exec(line)
    if (header) {
      section = out.get(header[1]) ?? new Map()
      out.set(header[1], section)
      continue
    }
    QUOTED.lastIndex = 0
    const key = QUOTED.exec(line)
    if (!key) continue
    const rest = line.slice(QUOTED.lastIndex).replace(/^\s*=\s*/, '')
    if (rest.startsWith('"')) {
      QUOTED.lastIndex = 0
      const value = QUOTED.exec(rest)
      if (value) section.set(unescape(key[1]), unescape(value[1]))
    } else if (rest.startsWith('{')) {
      const forms: Record<string, string> = {}
      for (const match of rest.matchAll(/(\w+)\s*=\s*"((?:[^"\\]|\\.)*)"/g)) forms[match[1]] = unescape(match[2])
      section.set(unescape(key[1]), forms)
    }
  }
  return out
}

/** The catalogs, by file name (`zh-hans`), as `import.meta.glob` loaders. */
const CATALOG_FILES = import.meta.glob('./i18n/*.toml', { query: '?raw', import: 'default' }) as Record<string, () => Promise<string>>

async function loadCatalog(name: string): Promise<TomlCatalog | null> {
  const entry = Object.entries(CATALOG_FILES).find(([path]) => path.split('/').pop()!.replace(/\.toml$/, '').toLowerCase() === name)
  return entry ? parseCatalog(String(await entry[1]())) : null
}

/** Values for `{name}` placeholders; `n` also picks a plural form. */
export type Values = Record<string, string | number>

/**
 * The editor's text function: `t(key)` for this editor's and kit-editor's own keys, and
 * `t(english)` for the editor's labels, with `{name}` placeholders filled from `values`.
 */
export type DesignStrings = {
  locale: string
  t: (key: string, values?: Values) => string
  /** An engine command's label by id (the `[commands]` catalog), else `english`. */
  command: (id: string, english: string) => string
  /** A main-menu item's label by command id (the `[menu]` catalog), else the command's. */
  menuLabel: (id: string, english: string) => string
  /** English → translation, for kit-editor's menus and dialogs (command titles, menu names). */
  phrase: Phrases
}

function fill(text: string, values?: Values) {
  return values ? text.replace(/\{(\w+)\}/g, (match, name: string) => (name in values ? String(values[name]) : match)) : text
}

/** The own catalogs for `locale`, best first, with kit-editor's under each. */
function ownChain(locale: string): Catalog[] {
  const merged: Record<string, Catalog> = { ...KIT_UI_CATALOGS }
  for (const [tag, catalog] of Object.entries(CATALOGS)) merged[tag] = { ...merged[tag], ...catalog }
  const pick = (tag: string) => merged[tag] ?? Object.entries(merged).find(([key]) => key.split('-')[0] === tag)?.[1]
  return [locale, locale.split('-')[0], 'en-US'].map(pick).filter((catalog): catalog is Catalog => Boolean(catalog))
}

function phrasesFor(locale: string): Record<string, string> | null {
  const names = catalogNames(locale).concat(locale.toLowerCase())
  for (const name of names) {
    const found = Object.entries(PHRASES).find(([key]) => key.toLowerCase() === name)
    if (found) return found[1]
  }
  return null
}

/** Builds the strings for `locale` from the catalogs already parsed (English when `local` is null). */
export function makeStrings(locale: string, english: TomlCatalog | null, local: TomlCatalog | null): DesignStrings {
  const own = ownChain(locale)
  const isEnglish = locale.toLowerCase().startsWith('en')
  const ui = isEnglish ? null : (local?.get('ui') ?? null)
  const extra = isEnglish ? null : phrasesFor(locale)
  const commands = isEnglish ? null : (local?.get('commands') ?? null)
  const menu = isEnglish ? null : (local?.get('menu') ?? null)
  const plural = new Intl.PluralRules(locale)
  // English command titles → their translation, through the command ids both catalogs share.
  const titles = new Map<string, string>()
  if (commands && english) {
    for (const [id, title] of english.get('commands') ?? []) {
      const translated = commands.get(id)
      if (typeof title === 'string' && typeof translated === 'string') titles.set(title, translated)
    }
  }
  const form = (entry: Entry, values?: Values) => {
    if (typeof entry === 'string') return entry
    const n = values && typeof values.n === 'number' ? values.n : 1
    return entry[plural.select(n)] ?? entry.other ?? Object.values(entry)[0] ?? ''
  }
  // The English catalog last: it holds the plural forms of English text.
  const catalogText = (key: string, values?: Values): string | null => {
    const entry = ui?.get(key) ?? extra?.[key] ?? titles.get(key) ?? english?.get('ui')?.get(key)
    return entry === undefined ? null : form(entry, values)
  }
  const t = (key: string, values?: Values) => {
    const mine = own.find((catalog) => key in catalog)?.[key]
    if (mine !== undefined) return fill(mine, values)
    return fill(catalogText(key, values) ?? key, values)
  }
  const command = (id: string, fallback: string) => {
    const entry = commands?.get(id)
    return typeof entry === 'string' ? entry : t(fallback)
  }
  const menuLabel = (id: string, fallback: string) => {
    const entry = menu?.get(id)
    return typeof entry === 'string' ? entry : command(id, fallback)
  }
  const phrase: Phrases = (text) => {
    if (isEnglish) return text
    const entry = ui?.get(text) ?? extra?.[text] ?? titles.get(text)
    return entry === undefined ? text : form(entry)
  }
  return { locale, t, command, menuLabel, phrase }
}

/** Loads the catalogs for `locale` (English always, for command ids and plurals). */
export async function loadStrings(locale: string): Promise<DesignStrings> {
  const english = await loadCatalog('en')
  const name = catalogNames(locale).find((candidate) => Object.keys(CATALOG_FILES).some((path) => path.toLowerCase().endsWith(`/${candidate}.toml`)))
  const local = name && name !== 'en' ? await loadCatalog(name) : null
  return makeStrings(locale, english, local)
}
