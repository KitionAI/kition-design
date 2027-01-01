// Original hand-drawn controls. Each starts with the same empty page a person gets.
// Keep the last ten apart when choosing how to measure the first ten.
import { DesignDocument, run } from './engine.mjs'

const root = 'page:page'
const fill = (rgb) => ({ color: { rgb } })

function pen(doc, parent = root) {
  const add = (kind, params) => run(doc, kind + '.add', { parent, ...params }).id
  const box = (name, rgb, x, y, width, height, geometry) =>
    add('shape', { name, frame: { x, y, width, height }, fill: fill(rgb), geometry })
  const disc = (name, rgb, x, y, size) => box(name, rgb, x, y, size, size, { preset: 'ellipse' })
  const path = (name, rgb, x, y, width, height, d) =>
    box(name, rgb, x, y, width, height, { paths: [{ width, height, d, filled: true, stroked: false }] })
  const type = (name, text, rgb, x, y, fontSize, fontFamily = 'Inter', fontWeight = 600) =>
    add('text', { name, text, frame: { x, y }, color: { rgb }, fontFamily, fontSize, fontWeight, lineSpacing: 1.08 })
  const group = (name, x, y, width, height) => pen(doc, add('frame', { name, frame: { x, y, width, height } }))
  return { box, disc, path, type, group, add }
}

function page(name, width, height, paper, paint, damage) {
  return {
    name, width, height, damage,
    draw(doc) {
      run(doc, 'page.set', { id: root, fill: fill(paper) })
      paint(pen(doc))
    },
  }
}

// The measuring code never sees the name of the layer being changed.
function change(rule, name, fields) {
  return {
    rule,
    apply(doc) {
      const { layers } = run(doc, 'file.inspect', {}).pages[0]
      const { id, kind } = layers.find((layer) => layer.name === name)
      if (kind === 'text') run(doc, 'text.set', { id, ...fields })
      else run(doc, 'layer.set', { ids: [id], ...fields })
    },
  }
}

const sc = 'Screen Sans SC'
const brush = 'Ma Shan Zheng'
const display = 'Bricolage Grotesque'
const mono = 'JetBrains Mono'

const development = [
  page('roller-disco', 1080, 1440, '#261450', ({ type, path, box, disc }) => {
    const lemon = '#E2FF60'
    type('Title', 'Roller\ndisco', lemon, 82, 72, 202, display, 800)
    type('Place', 'Linden Rink', '#FFF6E7', 82, 550, 58)
    type('Date', '26 JUL   /   8 PM', '#FFF6E7', 82, 1300, 52, mono)
    path('Boot', '#FF7ABD', 180, 683, 720, 350, 'M0 0 H300 C327 210 720 90 720 305 V350 H0 Z')
    box('Cuff', lemon, 180, 683, 305, 35)
    box('Sole', '#FFF6E7', 180, 1033, 720, 32)
    for (let i = 0; i < 3; i++) box('Lace', '#261450', 405 + 42 * i, 743 + 42 * i, 88, 18)
    for (const x of [230, 680]) {
      disc('Wheel', lemon, x, 1065, 170)
      disc('Hub', '#261450', x + 51, 1116, 68)
    }
  }, change('heading', 'Title', { frame: { y: 552 } })),

  page('evening-ferry', 1200, 630, '#102C42', ({ type, box, disc, path }) => {
    type('Title', '夜航渡船', '#FFF4D2', 72, 55, 138, brush, 400)
    type('Departure', '八月每晚七点', '#FFBF57', 72, 276, 50, sc)
    type('Route', '沙角码头至月湾', '#FFF4D2', 72, 347, 50, sc)
    disc('Moon', '#FFBF57', 845, 55, 184)
    box('Chimney', '#F07453', 792, 287, 60, 62)
    box('Cabin', '#FFF4D2', 697, 347, 305, 70)
    for (let i = 0; i < 6; i++) box('Window', '#102C42', 721 + 45 * i, 365, 29, 35)
    path('Hull', '#F07453', 572, 417, 550, 73, 'M0 0 H550 L480 73 H55 Z')
    box('Water', '#318598', 0, 490, 1200, 140)
  }, change('across', 'Water', { frame: { width: 600 } })),

  page('umbra', 1280, 720, '#1C1633', ({ type, group }) => {
    type('Edition', 'FIELD GUIDE   04', '#FFB585', 72, 90, 46, mono)
    type('Title', 'Umbra', '#FFF2DF', 72, 235, 151, 'Lora', 700)
    type('Subtitle', 'How to watch\nan eclipse', '#FFF2DF', 72, 498, 60)
    const sky = group('Sky', 650, 72, 576, 576)
    sky.disc('Glow', '#63325B', 0, 0, 576)
    sky.disc('Corona', '#E35E53', 42, 42, 492)
    sky.disc('Sun', '#FFCE83', 78, 78, 420)
    sky.disc('Moon', '#1C1633', 78, 92, 406)
  }, change('balance', 'Sky', { hidden: true })),

  page('citrus', 1080, 1080, '#FFF0D9', ({ type, path, disc, box }) => {
    type('Title', '橘子熟了', '#203D2D', 90, 62, 174, brush, 400)
    type('Place', '长溪果园', '#203D2D', 90, 373, 60, sc, 700)
    type('Date', '十月开放采摘', '#203D2D', 90, 468, 53, sc)
    box('Rule', '#203D2D', 90, 568, 290, 9)
    disc('Fruit', '#F26D26', 435, 443, 537)
    path('Leaf', '#20714A', 671, 295, 264, 171, 'M0 171 C5 62 90 0 264 0 C253 128 119 169 0 171 Z')
    for (let i = 0; i < 3; i++) disc('Dimple', '#CE441E', 520 + 53 * i, 771 + 32 * i, 17)
  }, change('contrast', 'Place', { color: { rgb: '#FFF0D9' } })),

  page('rally', 900, 383, '#174836', ({ type, disc, path }) => {
    type('Title', 'First serve', '#FFFFFF', 50, 47, 94, display, 800)
    type('Level', 'Tennis for beginners', '#DCF956', 50, 190, 43)
    type('Time', 'Sunday at nine', '#FFFFFF', 50, 265, 37)
    disc('Ball', '#DCF956', 575, 54, 274)
    path('Seams', '#FFFFFF', 597, 113, 230, 156,
      'M0 0 C69 16 69 140 0 156 L0 141 C50 116 50 40 0 15 Z M230 0 C161 16 161 140 230 156 L230 141 C180 116 180 40 230 15 Z')
  }, change('shape', 'Ball', { frame: { height: 80 } })),

  page('ink-lab', 1080, 1920, '#F8EDDC', ({ type, disc, box }) => {
    type('Title', 'Ink lab', '#222127', 74, 62, 230, display, 800)
    type('Subtitle', 'A two-colour print class', '#222127', 84, 368, 66)
    for (let row = 0; row < 3; row++) {
      for (let col = 0; col < 3; col++) {
        const x = 84 + col * 310
        const y = 554 + row * 316
        disc('First pass', '#008DA1', x, y, 214)
        disc('Second pass', '#FC624C', x + 39 * col, y + 39 * row, 214)
      }
    }
    box('Rule', '#222127', 84, 1560, 910, 10)
    type('Date', '14 MARCH', '#222127', 84, 1632, 58, mono)
    type('Place', 'Type Yard, Studio 3', '#222127', 84, 1738, 58)
  }, change('words', 'Place', { text: 'Type Yard, Studio 4' })),

  page('last-train', 1500, 500, '#FFDA61', ({ type, disc, box }) => {
    type('Title', '末班车', '#181F39', 65, 135, 158, sc, 700)
    box('Track', '#181F39', 682, 239, 676, 20)
    for (const [index, station, time] of [[0, '柳堤', '21:32'], [1, '古城', '21:45'], [2, '西山', '22:00']]) {
      const x = 682 + index * 338
      disc('Stop', '#181F39', x - 33, 216, 66)
      disc('Platform', '#FFFFFF', x - 15, 234, 30)
      type('Station', station, '#181F39', x - 60, 85, 60, sc)
      type('Departure', time, '#181F39', x - 87, 343, 58, mono)
    }
  }, change('margins', 'Title', { frame: { x: 0 } })),

  page('reading-room', 1080, 1440, '#FFF9E8', ({ type, box }) => {
    type('Title', '阅览室指南', '#40253A', 80, 68, 161, sc, 700)
    type('Hours', '每日开放  08:00 – 20:00', '#40253A', 80, 294, 53, sc)
    for (const [i, label, color] of [[0, '三楼    地方志', '#823049'], [1, '二楼    儿童读物', '#5F345E'], [2, '一楼    报纸与期刊', '#40253A']]) {
      box('Step', color, 80, 473 + i * 283, 693 + 112 * i, 253)
      type('Floor', label, '#FFF9E8', 130, 554 + i * 283, 68, sc, 700)
    }
  }, change('readable', 'Hours', { fontSize: 8 })),

  page('shorebirds', 842, 1191, '#CCE6E9', ({ type, box, disc, path }) => {
    const ink = '#123042'
    type('Series', 'DUNE WALKS    /    08', ink, 58, 60, 42, mono)
    type('Title', 'Shorebirds', ink, 58, 168, 122, 'Lora', 700)
    box('Leg', ink, 364, 685, 16, 202)
    box('Leg', ink, 454, 685, 16, 202)
    path('Body', '#FFFAEA', 112, 442, 482, 322, 'M0 95 C220 168 260 17 365 0 L482 2 C465 359 209 445 0 95 Z')
    path('Wing', ink, 78, 534, 372, 172, 'M0 0 C96 44 296 13 372 13 C295 219 177 221 0 0 Z')
    path('Bill', '#CC5429', 572, 431, 211, 48, 'M0 0 L211 32 L0 48 Z')
    disc('Head', '#FFFAEA', 415, 354, 180)
    disc('Eye', ink, 519, 403, 22)
    box('Shore', ink, 58, 882, 726, 9)
    type('Place', 'Meet at South Point', ink, 58, 974, 48)
    type('Date', '3 May at sunrise', ink, 58, 1054, 48)
  }, { rule: 'visibility', apply: (doc) => pen(doc).box('Cover', '#123042', 49, 962, 735, 83) }),

  page('loom', 1080, 1080, '#602342', ({ type, box }) => {
    const thread = ['#FFA15B', '#FFF2D0', '#F35364']
    for (let i = 0; i < 6; i++) {
      box('Warp', thread[i % 3], 66 + i * 162, 0, 138, 596)
    }
    for (let i = 0; i < 3; i++) {
      box('Weft', '#86BCD5', 0, 64 + i * 162, 1080, 138)
      for (let j = i % 2; j < 6; j += 2) box('Crossing', thread[j % 3], 66 + j * 162, 64 + i * 162, 138, 138)
    }
    type('Title', '织布工坊', '#FFF2D0', 81, 652, 165, brush, 400)
    type('Place', '六月十五日     柳巷九号', '#FFF2D0', 81, 912, 54, sc)
  }, change('words', 'Place', { text: '六月十五日     柳巷九号 柳巷九号' })),
]

// Make the film still from scratch so the picture probe needs no outside asset.
function still() {
  const art = DesignDocument.create('Still.kdesign', 840, 504)
  try {
    const { box, disc, path } = pen(art)
    box('Sunset', '#E76549', 0, 0, 840, 504)
    disc('Sun', '#FFDE8F', 496, 58, 247)
    path('Cliff', '#873452', 0, 107, 840, 397, 'M0 0 L185 39 L260 185 L441 295 L840 161 V397 H0 Z')
    box('Tower', '#201B36', 245, 72, 47, 250)
    box('Light', '#FFDE8F', 253, 85, 31, 29)
    path('Coast', '#201B36', 0, 232, 840, 272, 'M0 0 L350 62 L429 218 L659 232 L840 124 V272 H0 Z')
    return run(art, 'file.render', { target: { objectId: root } }).png
  } finally {
    art.free()
  }
}

const heldOut = [
  page('open-studios', 1080, 1080, '#123B7E', ({ type, box }) => {
    const chalk = '#FFF9DF'
    const lime = '#D3FA89'
    type('Title', 'Open studios', chalk, 76, 60, 136, display, 800)
    type('When', 'SATURDAY     /     10–4', lime, 76, 248, 53, mono)
    box('Plan', chalk, 76, 378, 928, 608)
    box('Hall', '#123B7E', 90, 392, 900, 580)
    box('Partition', chalk, 550, 392, 14, 350)
    box('Wall', chalk, 90, 728, 249, 14)
    box('Wall', chalk, 470, 728, 222, 14)
    box('Wall', chalk, 828, 728, 162, 14)
    box('Door', lime, 347, 728, 14, 106)
    box('Door', lime, 806, 728, 14, 106)
    type('Studio', 'Ceramics', chalk, 166, 518, 61)
    type('Studio', 'Print', chalk, 700, 518, 61)
    type('Entry', 'Main entrance', lime, 305, 853, 59)
  }),

  page('postmark', 1200, 630, '#FFE9CB', ({ type, box, disc, path }) => {
    type('Title', '远方来信', '#773732', 72, 83, 130, brush, 400)
    type('Where', '雁栖集邮展', '#773732', 72, 333, 61, sc, 700)
    type('When', '五月三日至七日', '#773732', 72, 444, 49, sc)
    box('Stamp', '#AC392D', 676, 72, 456, 486)
    for (let i = 0; i < 9; i++) {
      for (const y of [61, 547]) disc('Perforation', '#FFE9CB', 701 + 48 * i, y, 22)
      for (const x of [665, 1121]) disc('Perforation', '#FFE9CB', x, 112 + 48 * i, 22)
    }
    disc('Sky', '#F47C56', 746, 155, 316)
    path('Swallow', '#FFFAE8', 706, 216, 395, 195, 'M0 21 L157 65 L395 0 L206 118 L234 195 L156 140 L76 168 L113 107 Z')
  }),

  page('tidal-forms', 842, 1191, '#4B2136', ({ type, path, disc }) => {
    const sand = '#FFD8BD'
    type('Series', 'SCULPTURE     /     07', sand, 62, 68, 39, mono)
    type('Title', 'Tidal forms', '#FFF5D8', 62, 165, 117, 'Lora', 600)
    for (let i = 0; i < 7; i++) {
      const inset = 38 * i
      const w = 700 - 2 * inset
      const h = 548 - 2 * inset
      path('Shell', i % 2 ? '#4B2136' : sand, 71 + inset, 367 + inset, w, h,
        `M0 0 C${w} 0 ${w} ${h} ${w} ${h} C0 ${h} 0 0 0 0 Z`)
    }
    disc('Pearl', '#FFFCF4', 364, 584, 114)
    type('Where', 'Grey Salt Gallery', sand, 62, 998, 49)
    type('When', '12 August – 14 September', sand, 62, 1070, 42)
  }),

  page('kite', 1080, 1920, '#A2E0F3', ({ type, path, box, disc }) => {
    type('Title', '风筝大会', '#183758', 95, 114, 210, brush, 400)
    type('Date', '四月第二个周六', '#183758', 95, 413, 62, sc)
    disc('Sun', '#FFE886', 753, 550, 214)
    path('Cord', '#183758', 99, 1262, 432, 400, 'M0 400 C455 232 10 104 426 0 L432 12 C36 140 464 249 18 400 Z')
    const colors = ['#E05436', '#F58C53', '#FFE886', '#183758']
    const sails = ['M0 212 L298 0 V212 Z', 'M298 0 L596 212 H298 Z', 'M0 212 H298 V682 Z', 'M298 212 H596 L298 682 Z']
    sails.forEach((d, i) => path('Sail', colors[i], 233, 595, 596, 682, d))
    box('Field', '#183758', 0, 1650, 1080, 270)
    type('Where', '河畔公园东草坪', '#FFE886', 95, 1730, 72, sc, 700)
  }),

  page('short-fiction', 1280, 720, '#222726', ({ type, box, add }) => {
    const mint = '#A7F4C7'
    box('Spine', mint, 0, 0, 38, 720)
    type('Series', 'NORTH PIERS JOURNAL', mint, 106, 80, 46, mono)
    type('Title', 'Send us\na story', '#FFF7E1', 106, 200, 144, 'Lora', 700)
    type('Deadline', 'Entries close on 2 June', '#FFF7E1', 106, 578, 49)
    box('Paper', '#FFFFFF', 785, 156, 408, 408)
    add('code', { name: 'Enter', frame: { x: 811, y: 182, width: 356 }, text: 'https://example.com/story' })
  }),

  page('repair-day', 900, 383, '#FFE5A7', ({ type, path, box, disc }) => {
    const iron = '#312D44'
    box('Handle', iron, 69, 171, 278, 42)
    disc('Head', iron, 52, 125, 133)
    disc('Gap', '#FFE5A7', 80, 153, 77)
    path('Jaw', iron, 290, 111, 146, 162, 'M0 81 C0 12 80 -31 146 30 L62 56 V106 L146 132 C80 193 0 150 0 81 Z')
    type('Title', '修理日', iron, 490, 61, 113, sc, 700)
    type('Place', '桥西社区工坊', iron, 490, 220, 47, sc)
  }),

  page('tideline', 1500, 500, '#F9DFB8', ({ type, path }) => {
    type('Title', 'Tide tables', '#143943', 62, 52, 139, 'Lora', 700)
    type('Place', 'Saltmarsh Bay', '#143943', 961, 76, 62)
    type('Issue', 'OCTOBER  01–15', '#143943', 961, 168, 51, mono)
    for (let i = 0; i < 5; i++) {
      path('Swell', '#117B82', 300 * i, 254, 300, 246, 'M0 174 C98 174 122 0 300 0 V246 H0 Z')
      path('Foam', '#143943', 300 * i, 329, 300, 171, 'M0 137 C120 144 220 0 300 0 V171 H0 Z')
    }
  }),

  page('go-school', 1080, 1440, '#F1C578', ({ type, box, disc }) => {
    const ink = '#282621'
    for (let i = 0; i < 8; i++) {
      box('File', ink, 79 + 131 * i, 0, 4, 814)
      box('Rank', ink, 0, 73 + 105 * i, 1080, 4)
    }
    for (const [file, rank, black] of [[1, 2, true], [2, 3, true], [2, 2, false], [3, 1, false], [3, 2, true], [3, 3, false], [5, 5, false], [6, 4, true]]) {
      disc('Stone', black ? ink : '#FFFBF2', 33 + 131 * file, 27 + 105 * rank, 96)
    }
    type('Title', '围棋入门', ink, 79, 902, 178, sc, 700)
    type('Place', '每周日下午两点     林园棋社', ink, 79, 1220, 55, sc)
  }),

  page('screening', 1080, 1440, '#201B36', ({ type, box, add }) => {
    type('Series', 'ROOFTOP CINEMA', '#FFDE8F', 91, 83, 52, mono)
    type('Title', 'The beacon', '#FFF5D8', 91, 219, 143, display, 800)
    box('Mat', '#FFF5D8', 91, 471, 898, 562)
    add('image', { name: 'Film still', data: still(), frame: { x: 120, y: 500, width: 840, height: 504 } })
    type('Showtime', '9 PM, Friday 16 July', '#FFF5D8', 91, 1140, 61)
    type('Where', 'Riverview Terrace', '#FFDE8F', 91, 1250, 55)
  }),

  page('pottery', 1080, 1080, '#F5E6DD', ({ type, box, path }) => {
    const rust = '#9E412A'
    type('Title', '手作陶器', '#4E2B2A', 74, 62, 172, brush, 400)
    path('Jug', rust, 76, 320, 396, 484, 'M136 0 H258 V95 C432 170 394 389 299 484 H98 C0 404 -48 174 136 95 Z')
    path('Glaze', '#F1BB7C', 131, 560, 269, 81, 'M0 0 L68 46 L136 0 L204 46 L269 0 V38 L204 81 L136 38 L68 81 L0 38 Z')
    path('Bowl', '#435C59', 488, 557, 508, 247, 'M0 0 H508 C462 180 388 247 254 247 C120 247 46 180 0 0 Z')
    box('Shelf', '#4E2B2A', 74, 804, 922, 18)
    type('Details', '南坡陶室     十一月开放日', '#4E2B2A', 74, 910, 60, sc)
  }),
]

export const pages = [
  ...development.map((design) => ({ ...design, set: 'development' })),
  ...heldOut.map((design) => ({ ...design, set: 'held-out' })),
]
