/** Ready designs to begin with: an arrangement and a look with words that show what it is for. Names and places are made up. */
import type { Plan } from './build'
import type { Kind } from './kinds'
import { lookOf, LOOKS } from './looks'
import type { Words } from './words'

type Language = 'en' | 'zh'
type Entry = readonly [kind: Kind, arrangement: string, look: string, words: Readonly<Record<Language, Words>>, mark?: string]

const ENTRIES: readonly Entry[] = [
  ['poster', 'sunrise', 'harvest', {
    zh: { title: '秋日市集', subtitle: '把一整个秋天，搬到江边', details: ['10 月 10 日 周六 10:00–18:00', '老码头 3 号仓，免费入场'], action: '来逛逛' },
    en: { title: 'Autumn Market', subtitle: 'A whole season, down by the river', details: ['Saturday 10 October, 10:00–18:00', 'Old Pier, Shed 3, free entry'], action: 'Come by' },
  }],
  ['poster', 'bands', 'espresso', {
    zh: { kicker: '拾光咖啡', title: '新店开业', subtitle: '前三天，全场第二杯半价', details: ['1 月 16 日至 18 日 8:00–21:00', '梧桐路 28 号'] },
    en: { kicker: 'Daylight Coffee', title: 'Now Open', subtitle: 'Second cup half price for three days', details: ['16 to 18 January, 8:00–21:00', '28 Plane Tree Road'] },
  }],
  ['poster', 'loud', 'signal', {
    zh: { kicker: '招聘', title: '来和我们\n一起做事', subtitle: '产品、设计、工程，都在找人', details: ['简历发到 jobs@example.com'], brand: '北岸工作室' },
    en: { kicker: 'We are hiring', title: 'Come build with us', subtitle: 'Product, design and engineering', details: ['jobs@example.com'], brand: 'Northbank Studio' },
  }],
  ['poster', 'figure', 'pop', {
    zh: { kicker: '低至', title: '年中大促', figure: '5折', subtitle: '全场都参加，只有三天', details: ['6 月 16 日至 18 日'], action: '现在去看' },
    en: { kicker: 'Up to', title: 'Summer Sale', figure: '50%', subtitle: 'Everything, for three days only', details: ['16 to 18 June'], action: 'Shop now' },
  }],
  ['poster', 'hills', 'meadow', {
    zh: { kicker: '周末去山里', title: '春日徒步', subtitle: '八公里，慢慢走，带上水和好心情', details: ['4 月 12 日 早上 7:30 集合', '青石岭东门'], action: '我要参加' },
    en: { kicker: 'A weekend in the hills', title: 'Spring Walk', subtitle: 'Eight easy kilometers, bring water', details: ['12 April, meet at 7:30', 'Greystone East Gate'], action: 'Join in' },
  }],
  ['poster', 'blocks', 'lagoon', {
    zh: { kicker: '设计分享会', title: '好用的东西\n长什么样', details: ['11 月 8 日 周五 19:00', '城南图书馆二楼'], action: '免费报名' },
    en: { kicker: 'Design talk', title: 'What useful things look like', details: ['Friday 8 November, 19:00', 'South Library, second floor'], action: 'Free seats' },
  }],
  ['poster', 'list', 'slate', {
    zh: { kicker: '新人必看', title: '入职第一周', details: ['领电脑，开通账号', '和组长聊一次目标', '认识三位合作的同事', '读完产品手册', '交出第一个小改动'], action: '有问题找小林', brand: '北岸工作室' },
    en: { kicker: 'New here?', title: 'Your first week', details: ['Collect your laptop and accounts', 'Talk goals with your lead', 'Meet three people you work with', 'Read the product handbook', 'Ship one small change'], action: 'Ask Lin', brand: 'Northbank Studio' },
  }],
  ['poster', 'label', 'night', {
    zh: { kicker: '新功能', title: '一句话\n生成整份周报', subtitle: '会议、任务、数据自动汇总', details: ['今天起对所有用户开放'], action: '去试试' },
    en: { kicker: 'New', title: 'One line,\nthe whole report', subtitle: 'Meetings, tasks and numbers in one place', details: ['Open to everyone from today'], action: 'Try it' },
  }],
  ['poster', 'arch', 'berry', {
    zh: { kicker: '花艺体验课', title: '做一束\n春天', subtitle: '一个下午，一束自己配的花', details: ['3 月 15 日 周六 14:00', '花房二楼，限 12 人'], action: '预约座位' },
    en: { kicker: 'Flower class', title: 'Tie a bunch of spring', subtitle: 'One afternoon, one bouquet of your own', details: ['Saturday 15 March, 14:00', 'The Glasshouse, 12 seats'], action: 'Book a seat' },
  }],
  ['poster', 'bands', 'festival', {
    zh: { title: '春节放假通知', subtitle: '提前给大家拜个早年', details: ['2 月 5 日至 13 日休息', '2 月 14 日正常营业'], action: '新年快乐' },
    en: { title: 'Holiday Hours', subtitle: 'A happy new year from all of us', details: ['Closed 5 to 13 February', 'Open again on the 14th'], action: 'Happy new year' },
  }],
  ['poster', 'sunrise', 'lagoon', {
    zh: { kicker: '暑期少儿营', title: '一起去海边', subtitle: '7 至 12 岁，会不会游泳都能来', details: ['7 月 6 日开营，共 10 天', '蓝湾海滨公园'], action: '报名' },
    en: { kicker: 'Summer camp', title: 'Off to the sea', subtitle: 'Ages 7 to 12, swimmers or not', details: ['Ten days from 6 July', 'Blue Bay Seaside Park'], action: 'Sign up' },
  }],
  ['poster', 'loud', 'plum', {
    zh: { kicker: '读书会', title: '慢慢读\n一本厚书', subtitle: '每周三晚上，一次三十页', details: ['周三 20:00', '转角书店'], action: '加入我们' },
    en: { kicker: 'Book club', title: 'One thick book, slowly', subtitle: 'Wednesday nights, thirty pages at a time', details: ['Wednesdays, 20:00', 'Corner Books'], action: 'Join us' },
  }],
  ['post', 'quote', 'ivory', {
    zh: { title: '先把一件小事做完，再谈更大的事。', brand: '每周一句' },
    en: { title: 'Finish one small thing before you plan a larger one.', brand: 'A line a week' },
  }],
  ['post', 'label', 'pop', {
    zh: { title: '早起的\n五个办法', subtitle: '第三个最管用', action: '收藏慢慢看' },
    en: { title: 'Five ways\nto wake early', subtitle: 'The third works best', action: 'Save this' },
  }],
  ['post', 'list', 'harvest', {
    zh: { kicker: '周末菜单', title: '在家做一顿', details: ['番茄炖牛腩', '蒜香小青菜', '玉米排骨汤'], action: '买菜去' },
    en: { kicker: 'Weekend menu', title: 'Dinner at home', details: ['Beef and tomato stew', 'Garlic greens', 'Corn and rib soup'], action: 'Get the list' },
  }],
  ['post', 'figure', 'signal', {
    zh: { kicker: '到手价', title: '热到下班的杯子', figure: '¥129', subtitle: '12 小时保温，480 毫升', action: '去下单' },
    en: { kicker: 'Only', title: 'Hot until you leave', figure: '$29', subtitle: 'Twelve hours warm, 480 ml', action: 'Order' },
  }],
  ['post', 'loud', 'slate', {
    zh: { kicker: '公告', title: '今晚维护', subtitle: '23:00 到次日 1:00 暂停服务', brand: '服务中心' },
    en: { kicker: 'Notice', title: 'Down tonight', subtitle: 'No service from 23:00 to 1:00', brand: 'Service desk' },
  }],
  ['post', 'blocks', 'berry', {
    zh: { kicker: '本月新品', title: '草莓季', subtitle: '每天早上现做', details: ['售完为止'], brand: '小满烘焙' },
    en: { kicker: 'New this month', title: 'Strawberry season', subtitle: 'Baked fresh each morning', details: ['While they last'], brand: 'Little Oven' },
  }],
  ['cover', 'label', 'signal', {
    zh: { kicker: '团队实验', title: '我们为什么\n不再开周会', subtitle: '一个 40 人团队的 90 天' },
    en: { kicker: 'Team notes', title: 'Why we stopped\nweekly meetings', subtitle: 'Ninety days in a team of forty' },
  }],
  ['cover', 'sunrise', 'espresso', {
    zh: { kicker: '生活', title: '一个人吃饭\n也要好好吃', subtitle: '五道十五分钟的菜' },
    en: { kicker: 'Living', title: 'Cooking for one', subtitle: 'Five dishes in fifteen minutes' },
  }],
  ['cover', 'blocks', 'night', {
    zh: { kicker: '技术', title: '把页面做快一倍', subtitle: '我们改了这三处', brand: '工程博客' },
    en: { kicker: 'Engineering', title: 'Twice as fast', subtitle: 'The three things we changed', brand: 'Engineering blog' },
  }],
  ['cover', 'hills', 'lagoon', {
    zh: { kicker: '旅行', title: '七天走完环湖路', subtitle: '路线、住处和花费', details: ['附地图'] },
    en: { kicker: 'Travel', title: 'Around the lake in seven days', subtitle: 'The route, the beds and the bill', details: ['With a map'] },
  }],
  ['invitation', 'invitation', 'festival', {
    zh: { kicker: '诚邀您出席', title: '周年答谢宴', subtitle: '谢谢您陪我们走过十年', details: ['12 月 20 日 周六 18:00', '云顶酒店三楼宴会厅'] },
    en: { kicker: 'You are invited', title: 'Ten Years Dinner', subtitle: 'Thank you for a decade together', details: ['Saturday 20 December, 18:00', 'Hilltop Hotel, Ballroom'] },
  }],
  ['invitation', 'arch', 'ivory', {
    zh: { kicker: '我们结婚了', title: '知夏\n明远', subtitle: '想请你来做见证', details: ['5 月 18 日 周日 11:30', '湖畔草坪'] },
    en: { kicker: 'We are getting married', title: 'Ada & Jun', subtitle: 'We would love to have you there', details: ['Sunday 18 May, 11:30', 'The Lakeside Lawn'] },
  }],
  ['invitation', 'invitation', 'lagoon', {
    zh: { kicker: '生日会', title: '小满五岁啦', subtitle: '蛋糕、气球和一整个下午', details: ['8 月 2 日 周六 15:00', '家里见'], action: '记得来呀' },
    en: { kicker: 'Birthday party', title: 'Mia turns five', subtitle: 'Cake, balloons and a whole afternoon', details: ['Saturday 2 August, 15:00', 'At our place'], action: 'Say yes' },
  }],
  ['card', 'cardPlain', 'ivory', {
    zh: { title: '林知夏', subtitle: '人像与纪实摄影师', details: ['hello@example.com', '+86 000 0000 0000', 'example.com'] },
    en: { title: 'Zhixia Lin', subtitle: 'Portrait and documentary photographer', details: ['hello@example.com', '+00 000 000 000', 'example.com'] },
  }],
  ['card', 'cardCenter', 'harvest', {
    zh: { title: '小满烘焙', subtitle: '每天早上现做', details: ['梧桐路 28 号', '010-0000-0000'] },
    en: { title: 'Little Oven', subtitle: 'Baked fresh each morning', details: ['28 Plane Tree Road', '000 0000 0000'] },
  }],
  ['card', 'cardPattern', 'slate', {
    zh: { title: '周明远', subtitle: '产品经理，北岸工作室', details: ['ming@example.com', '+86 000 0000 0000'] },
    en: { title: 'Ming Zhou', subtitle: 'Product manager, Northbank', details: ['ming@example.com', '+00 000 000 000'] },
  }],
  ['logo', 'logo.above', 'espresso', { zh: { title: '拾光咖啡', subtitle: '好好喝一杯' }, en: { title: 'Daylight', subtitle: 'COFFEE ROASTERS' } }, 'cup'],
  ['logo', 'logo.beside', 'lagoon', { zh: { title: '北岸', subtitle: '海鲜小馆' }, en: { title: 'Northbank', subtitle: 'SEAFOOD' } }, 'wave'],
  ['logo', 'logo.tile', 'night', { zh: { title: '闪念', subtitle: '记下每个想法' }, en: { title: 'Sparknote', subtitle: 'KEEP EVERY IDEA' } }, 'spark'],
  ['logo', 'logo.letter', 'berry', { zh: { title: '小满烘焙', subtitle: '每天早上现做' }, en: { title: 'Little Oven', subtitle: 'BAKED DAILY' } }],
  ['logo', 'logo.dark', 'harvest', { zh: { title: '青石岭', subtitle: '户外俱乐部' }, en: { title: 'Greystone', subtitle: 'OUTDOOR CLUB' } }, 'peak'],
  ['logo', 'logo.word', 'signal', { zh: { title: '转角', subtitle: '独立书店' }, en: { title: 'corner', subtitle: 'INDEPENDENT BOOKS' } }],
  ['logo', 'logo.stamp', 'meadow', { zh: { title: '半亩田', subtitle: '自己种，自己卖' }, en: { title: 'Halfacre', subtitle: 'GROWN HERE' } }, 'sprout'],
  ['logo', 'logo.arch', 'plum', { zh: { title: '暮色酒馆', subtitle: '七点以后见' }, en: { title: 'Dusk', subtitle: 'WINE BAR' } }],
  ['logo', 'logo.darkBeside', 'slate', { zh: { title: '稳进', subtitle: '数据顾问' }, en: { title: 'Steadily', subtitle: 'DATA ADVISERS' } }, 'bars'],
]

/** The ready designs in one language. */
export const ready = (language: Language): readonly Plan[] =>
  ENTRIES.map(([kind, arrangement, look, words, mark]) => ({ kind, arrangement, look: lookOf(look) ?? LOOKS[0]!, words: words[language], ...(mark ? { mark } : {}) }))
