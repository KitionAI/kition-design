/**
 * Marks for logos: plain figures drawn for this kit, in 100 × 100. Each part has a color of the look; `hole`
 * is the color of what is behind the mark.
 */
export type MarkPaint = 'main' | 'accent' | 'hole'
export type MarkPart = { d: string; paint: MarkPaint; turn?: number }
/** `about`: words a person or a model finds it by. */
export type Mark = { id: string; about: string; parts: readonly MarkPart[] }

const disc = (x: number, y: number, r: number): string => `M${x - r} ${y}A${r} ${r} 0 1 1 ${x + r} ${y}A${r} ${r} 0 1 1 ${x - r} ${y}Z`
const box = (x: number, y: number, w: number, h: number, r = 0): string =>
  r ? `M${x + r} ${y}H${x + w - r}A${r} ${r} 0 0 1 ${x + w} ${y + r}V${y + h - r}A${r} ${r} 0 0 1 ${x + w - r} ${y + h}H${x + r}A${r} ${r} 0 0 1 ${x} ${y + h - r}V${y + r}A${r} ${r} 0 0 1 ${x + r} ${y}Z` : `M${x} ${y}H${x + w}V${y + h}H${x}Z`
const main = (d: string): MarkPart => ({ d, paint: 'main' })
const accent = (d: string): MarkPart => ({ d, paint: 'accent' })
const hole = (d: string): MarkPart => ({ d, paint: 'hole' })
/** `count` of one part about the middle. */
const around = (part: MarkPart, count: number, over = 360): MarkPart[] => Array.from({ length: count }, (_, at) => ({ ...part, turn: (at * over) / count }))
const mark = (id: string, about: string, ...parts: MarkPart[]): Mark => ({ id, about, parts })

export const MARKS: readonly Mark[] = [
  mark('sprout', 'plant, tea, organic, garden, health', main('M46 96V56C46 30 28 16 4 16C4 42 22 58 46 58Z'), accent('M54 96V48C54 22 72 6 96 6C96 34 78 50 54 50Z'), main(box(46, 50, 8, 46))),
  mark('leaf', 'nature, organic, clean, eco', main('M8 92C2 40 34 6 94 6C96 64 62 98 8 92Z'), hole('M14 90C30 62 48 44 74 28L77 32C54 50 38 66 22 92Z')),
  mark('sunrise', 'morning, travel, hope, hotel, energy', accent('M22 58A28 28 0 0 1 78 58Z'), main(box(6, 64, 88, 8, 4)), main(box(20, 78, 60, 8, 4)), main(box(34, 92, 32, 8, 4))),
  mark('peak', 'mountain, outdoors, strength, finance', main('M2 90L38 18L74 90Z'), accent('M44 90L70 40L98 90Z'), hole('M27.5 39L33 45L38 39L43 45L48.5 39L51.5 45L43.5 54L38 48L32.5 54L24.5 45Z')),
  mark('wave', 'sea, water, music, flow', main('M4 40C20 12 36 12 50 34C64 56 80 56 96 28V52C80 80 64 80 50 58C36 36 20 36 4 64Z'), accent('M4 72C20 44 36 44 50 66C64 88 80 88 96 60V70C80 98 64 98 50 76C36 54 20 54 4 82Z')),
  mark('cup', 'coffee, cafe, tea, bakery, breakfast', main('M12 34H74V62A26 26 0 0 1 48 88H38A26 26 0 0 1 12 62Z'), main('M72 40H80A16 16 0 0 1 80 72H70V64H80A8 8 0 0 0 80 48H72Z'), accent(box(28, 10, 7, 18, 3.5)), accent(box(44, 6, 7, 22, 3.5))),
  mark('spark', 'ai, idea, magic, new, clean', main('M50 2C54 36 64 46 98 50C64 54 54 64 50 98C46 64 36 54 2 50C36 46 46 36 50 2Z'), accent('M84 4C85 13 88 16 97 17C88 18 85 21 84 30C83 21 80 18 71 17C80 16 83 13 84 4Z')),
  mark('orbit', 'science, space, technology, network', main(disc(50, 50, 20)), ...around({ paint: 'accent', d: 'M50 6A44 16 0 0 1 50 6Z' }, 1), accent(disc(86, 24, 9)), main('M50 4A46 46 0 1 0 96 50H88A38 38 0 1 1 50 12Z')),
  mark('petals', 'beauty, flower, spa, wedding', ...around({ paint: 'main', d: 'M50 50C36 36 36 16 50 4C64 16 64 36 50 50Z' }, 6), accent(disc(50, 50, 10))),
  mark('bloom', 'family, children, friendly, community', ...around({ paint: 'main', d: disc(50, 24, 20) }, 5), accent(disc(50, 50, 14))),
  mark('stack', 'data, layers, storage, books, build', main('M50 4L96 28L50 52L4 28Z'), accent('M4 46L16 40L50 58L84 40L96 46L50 70Z'), main('M4 66L16 60L50 78L84 60L96 66L50 92Z')),
  mark('cube', 'box, logistics, build, product', main('M50 4L92 27L50 50L8 27Z'), accent('M6 33L47 56V98L6 75Z'), main('M94 33L53 56V98L94 75Z')),
  mark('talk', 'chat, message, service, teaching, language', main('M50 8C76 8 96 24 96 46C96 68 76 84 50 84C44 84 39 83 34 82L12 94L18 74C9 67 4 57 4 46C4 24 24 8 50 8Z'), hole(disc(30, 46, 6)), hole(disc(50, 46, 6)), accent(disc(70, 46, 6))),
  mark('bolt', 'energy, fast, sport, power', main(box(4, 4, 92, 92, 24)), accent('M56 14L26 56H48L42 86L74 42H52Z')),
  mark('home', 'house, property, interior, family', main('M50 6L96 46V94H62V64A12 12 0 0 0 38 64V94H4V46Z'), accent(disc(50, 42, 8))),
  mark('heart', 'love, health, charity, pet', main('M50 92C18 68 4 50 4 32C4 16 16 6 29 6C38 6 46 11 50 19C54 11 62 6 71 6C84 6 96 16 96 32C96 50 82 68 50 92Z'), accent(disc(72, 30, 9))),
  mark('paw', 'pet, dog, cat, animal', main('M50 48C66 48 80 64 80 78C80 90 70 94 62 90C54 86 46 86 38 90C30 94 20 90 20 78C20 64 34 48 50 48Z'), accent('M12 34A10 13 0 1 1 32 34A10 13 0 1 1 12 34Z'), accent('M32 18A10 14 0 1 1 52 18A10 14 0 1 1 32 18Z'), accent('M56 20A10 14 0 1 1 76 20A10 14 0 1 1 56 20Z'), accent('M76 40A9 12 0 1 1 94 40A9 12 0 1 1 76 40Z')),
  mark('fish', 'seafood, restaurant, sea', main('M4 50C20 22 48 16 70 40L94 22C88 40 88 60 94 78L70 60C48 84 20 78 4 50Z'), hole(disc(26, 44, 5)), accent('M44 34C52 44 52 56 44 66C40 56 40 44 44 34Z')),
  mark('bowl', 'food, noodles, rice, restaurant, kitchen', main('M4 46H96C96 70 80 86 66 88V94H34V88C20 86 4 70 4 46Z'), accent('M28 38C22 28 34 24 28 12H36C42 24 30 28 36 38Z'), accent('M48 38C42 28 54 24 48 8H56C62 24 50 28 56 38Z'), accent('M68 38C62 28 74 24 68 12H76C82 24 70 28 76 38Z')),
  mark('book', 'reading, school, education, publishing, library', main('M4 16C22 12 38 16 47 26V90C38 80 22 76 4 80Z'), accent('M96 16C78 12 62 16 53 26V90C62 80 78 76 96 80Z')),
  mark('lens', 'photography, camera, film, eye, search', main(disc(50, 50, 46)), hole(disc(50, 50, 32)), accent(disc(50, 50, 20)), hole(disc(60, 40, 6))),
  mark('play', 'video, music, media, game', main(disc(50, 50, 46)), accent('M40 28L74 50L40 72Z')),
  mark('knot', 'together, partner, trust, craft', main('M34 4H62A30 30 0 0 1 62 64H48V46H62A12 12 0 0 0 62 22H34A12 12 0 0 0 34 46H38V64H34A30 30 0 0 1 34 4Z'), accent('M66 96H38A30 30 0 0 1 38 36H52V54H38A12 12 0 0 0 38 78H66A12 12 0 0 0 66 54H62V36H66A30 30 0 0 1 66 96Z')),
  mark('arrows', 'growth, forward, delivery, sport', main('M4 88L40 50L4 12H34L70 50L34 88Z'), accent('M52 88L88 50L52 12H62L98 50L62 88Z')),
  mark('bars', 'growth, finance, data, consulting', accent(box(6, 56, 24, 38, 5)), main(box(38, 32, 24, 62, 5)), main(box(70, 6, 24, 88, 5))),
  mark('grid', 'design, architecture, modern, studio', main('M4 4H48V48A44 44 0 0 1 4 4Z'), accent(disc(74, 26, 22)), accent(box(4, 52, 44, 44)), main('M52 96A44 44 0 0 1 96 52V96Z')),
  mark('halves', 'balance, studio, fashion, minimal', main('M46 4V96A46 46 0 0 1 46 4Z'), accent('M54 4A46 46 0 0 1 54 96Z')),
  mark('moon', 'night, sleep, hotel, calm, bar', main('M64 6A46 46 0 1 0 94 68A38 38 0 0 1 64 6Z'), accent('M80 10C81 20 84 23 94 24C84 25 81 28 80 38C79 28 76 25 66 24C76 23 79 20 80 10Z')),
  mark('drop', 'water, oil, skincare, clean', main('M50 2C68 28 84 44 84 64A34 34 0 0 1 16 64C16 44 32 28 50 2Z'), accent('M50 88A24 24 0 0 0 74 64H64A14 14 0 0 1 50 78Z')),
  mark('flame', 'fire, barbecue, hot, fitness, spicy', main('M52 2C58 22 88 36 88 64A38 34 0 0 1 12 64C12 48 22 40 28 28C32 38 36 42 42 44C38 26 44 12 52 2Z'), accent('M50 54C56 64 68 68 68 80A18 16 0 0 1 32 80C32 70 44 66 50 54Z')),
  mark('shield', 'safety, law, insurance, trust', main('M50 2L92 16V48C92 74 74 90 50 98C26 90 8 74 8 48V16Z'), accent('M44 70L24 50L32 42L44 54L68 30L76 38Z')),
  mark('ribbon', 'gift, wedding, beauty, shop', main('M50 46C30 20 8 20 8 40C8 58 30 60 50 50C70 60 92 58 92 40C92 20 70 20 50 46Z'), accent('M46 52L26 94L38 88L46 96L52 58L58 96L64 88L76 94L54 52Z')),
]

/** What people call what a mark is about in Chinese. */
export const MARKS_ZH: Readonly<Record<string, string>> = {
  sprout: '植物 茶 有机 花园 园艺 健康 农 种', leaf: '自然 有机 环保 清洁', sunrise: '早 旅行 旅游 酒店 民宿 能源', peak: '山 户外 徒步 露营 金融', wave: '海 水 音乐 游泳', cup: '咖啡 茶 奶茶 面包 烘焙 早餐 饮',
  spark: '智能 人工智能 科技 创意 清洁 软件', orbit: '科学 太空 科技 网络 互联网', petals: '美容 花 护肤 婚礼 瑜伽', bloom: '家庭 儿童 孩子 幼儿 社区 亲子', stack: '数据 存储 建筑 资料', cube: '物流 快递 产品 建材 包装',
  talk: '聊天 客服 培训 语言 英语 咨询', bolt: '电 快 运动 充电 能源', home: '房 家居 装修 物业 民宿', heart: '爱 公益 医疗 健康 护理', paw: '宠物 狗 猫 动物', fish: '海鲜 鱼 餐厅 渔', bowl: '餐 面 米 火锅 小吃 厨房 饭 美食',
  book: '书 阅读 学校 教育 出版 图书', lens: '摄影 相机 影 眼镜 搜索', play: '视频 音乐 媒体 游戏 直播', knot: '合作 伙伴 手工 编织', arrows: '增长 配送 运动 出行 外卖', bars: '增长 金融 数据 顾问 投资 财务', grid: '设计 建筑 工作室 现代',
  halves: '平衡 工作室 时尚 服装', moon: '夜 睡 酒吧 酒馆 酒店', drop: '水 油 护肤 清洁 洗', flame: '火 烧烤 烤 健身 辣', shield: '安全 法律 律师 保险', ribbon: '礼物 礼品 婚礼 美妆 饰品',
}

const NAMES_ZH: Readonly<Record<string, string>> = {
  sprout: '嫩芽', leaf: '叶子', sunrise: '日出', peak: '山峰', wave: '波浪', cup: '杯子', spark: '星光', orbit: '轨道',
  petals: '花瓣', bloom: '花朵', stack: '叠层', cube: '方块', talk: '对话', bolt: '闪电', home: '房子', heart: '爱心',
  paw: '爪印', fish: '小鱼', bowl: '碗', book: '书本', lens: '镜头', play: '播放', knot: '绳结', arrows: '箭头',
  bars: '柱形', grid: '拼块', halves: '半圆', moon: '月亮', drop: '水滴', flame: '火焰', shield: '盾牌', ribbon: '蝴蝶结',
}

/** What a mark is called in a list. */
export const markName = ({ id }: Mark, language: 'en' | 'zh'): string => (language === 'zh' ? NAMES_ZH[id] : undefined) ?? id[0]!.toUpperCase() + id.slice(1)

export const markOf = (id: unknown): Mark | undefined => MARKS.find((one) => one.id === id)
