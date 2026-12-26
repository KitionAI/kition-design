/**
 * The menus package's own strings: text that is not upstream's (upstream labels translate through
 * `t()` and the upstream catalogs). Kept here, per package, with `en-US` required.
 */
import type { Values } from '../strings'

const enUS: Record<string, string> = {
  'import.noPicker': 'This host cannot pick files to import',
  'about.blurb': 'Interface design and prototyping, inside Kition.',
  'about.license': 'Licensed under Apache-2.0. Third-party notices are listed in the kit.',
  'import.notes': 'Kition Design doesn’t support every feature of these files yet. The notes list what was left out or changed in the imported copy; the original file is unchanged.',
  'missing.fonts': 'This file uses fonts this editor doesn’t have. Their text is drawn in a fallback font.',
  'preferences.host': 'Theme, language, interface size, motion and your name follow Kition’s settings.',
  'paste.tooLarge': 'The image is too large to paste (at most 256 MB)',
  'import.partly': 'Imported, leaving out {n} unsupported parts',
  'drop.import': 'Drop to import',
  'drop.open': 'Drop to open',
  'drop.document': 'Open {name} from Kition: a document dropped here is not opened in this one',
  'drop.unsupported': '{name} is not an image or SVG this editor can import',
  'asset.unavailable': 'Images can’t be added here: this app keeps no attachments for the design',
  'asset.notKept': 'The design was not saved: it has images, and this app keeps no attachments',
  'asset.missing': 'The design was not saved: one of its images has not loaded. Try again once it shows',
  'file.changedMeanwhile': 'The design was not saved: it was changed at the same time. Try again',
  'file.saveAsDesign': 'Save as Kition design',
  'file.savedAsDesign': 'Saved as {name}',
}

const zhCN: Record<string, string> = {
  'import.noPicker': '此宿主无法选择要导入的文件',
  'about.blurb': '界面设计与原型，在 Kition 中。',
  'about.license': '依据 Apache-2.0 授权。第三方声明列在套件中。',
  'import.notes': 'Kition Design 尚不支持这些文件的所有功能。注释列出了导入副本中被省略或更改的内容；原始文件保持不变。',
  'missing.fonts': '此文件使用了此编辑器没有的字体。其文本以后备字体绘制。',
  'preferences.host': '主题、语言、界面大小、动效和你的名字遵循 Kition 的设置。',
  'paste.tooLarge': '图片太大，无法粘贴（最多 256 MB）',
  'import.partly': '已导入，省略了 {n} 处不支持的内容',
  'drop.import': '松开以导入',
  'drop.open': '松开以打开',
  'drop.document': '请从 Kition 打开 {name}：拖到这里的文档不会在当前文档中打开',
  'drop.unsupported': '{name} 不是此编辑器能导入的图片或 SVG',
  'asset.unavailable': '无法在这里添加图片：此应用不为设计保存附件',
  'asset.notKept': '设计未保存：其中有图片，而此应用不保存附件',
  'asset.missing': '设计未保存：有一张图片尚未加载，请等它显示后再试',
  'file.changedMeanwhile': '设计未保存：保存的同时它又有了改动，请重试',
  'file.saveAsDesign': '另存为 Kition 设计',
  'file.savedAsDesign': '已另存为 {name}',
}

const CATALOGS: Record<string, Record<string, string>> = { 'en-US': enUS, 'zh-CN': zhCN }

/** This package's text for `key` in the editor's locale (English when the locale has none). */
export function own(designKit: { strings: { locale: string } }, key: string, values?: Values): string {
  const locale = designKit.strings.locale
  const catalog = CATALOGS[locale] ?? Object.entries(CATALOGS).find(([tag]) => tag.split('-')[0] === locale.split('-')[0])?.[1]
  const text = catalog?.[key] ?? enUS[key] ?? key
  return values ? text.replace(/\{(\w+)\}/g, (match, name: string) => (name in values ? String(values[name]) : match)) : text
}
