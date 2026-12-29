import { createRoot } from 'react-dom/client'
import { connectHost, createKitStrings, defineKitUi } from '@kition/base/editor'
import '@kition/base/editor/styles.css'
import './app.css'
import { App } from './App'
import { menuRows } from './menus'
import { CATALOGS, phrasesFor } from './strings'
import { railTools } from './tools'
import { SIDES } from './view/view'
import manifest from '../../kit.json'

const english = createKitStrings(CATALOGS, 'en-US')
/** The parts of the panels, by the strings that name them. */
const PANELS = { page: 'panel.page', place: 'panel.place', text: 'panel.text', picture: 'panel.picture', code: 'panel.code', layout: 'panel.layout', look: 'panel.look', colors: 'brand.colors', styles: 'brand.styles', arrangement: 'style.arrange', palette: 'style.colors', shapes: 'things.shapes', marks: 'things.marks', others: 'things.others' }

/** Every element this editor draws besides engine commands (Kit UI protocol section 9). */
const KIT_UI = defineKitUi({
  menus: menuRows(english),
  tools: railTools(english).map(({ id, label }) => ({ id: `tool:${id}`, label })),
  panels: [...Object.entries(PANELS), ...SIDES.map((side) => [`side-${side}`, `side.${side}`] as const)].map(([panel, label]) => ({ id: `panel:${panel}`, label })),
  tabs: [],
  groups: [],
  controls: [],
})

const root = createRoot(document.getElementById('root')!)

// Opened outside a host, the page says where it belongs instead of waiting forever.
const alone = window.setTimeout(() => {
  const t = createKitStrings(CATALOGS, navigator.language)
  root.render(<div className="kui-alone">{t('noHost')}</div>)
}, 3000)

void connectHost({
  id: manifest.id,
  version: manifest.version,
  capabilities: ['ai', 'kdm-state'],
  ui: KIT_UI,
  brand: manifest.ui.brand,
  display: manifest.ui.display,
  exports: manifest.exports,
  exportData: manifest.agent.export.data,
  agent: manifest.agent,
}).then((host) => {
  window.clearTimeout(alone)
  // No StrictMode: its doubled effects would open the document twice, in two engine workers.
  root.render(<App host={host} phrase={phrasesFor(host.init.locale)} />)
})
