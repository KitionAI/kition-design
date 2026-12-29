/**
 * What the person's model is asked (`host/generate`), and its answers. It writes words and picks among the
 * arrangements and looks there are; it is never asked where anything lies. An answer is a stranger's text: only
 * what is known by name is taken from it, and nothing is written before the person has seen it.
 */
import { hostRequestErrorReason, type KitGenerateParams, type KitGenerateResult } from '@kition/base/protocol'
import type { HostConnection } from '@kition/base/editor'
import { ARRANGEMENTS, arrangementOf, arrangementsFor, KINDS, type Arrangement, type Kind } from './kinds'
import { lookOf, lookWith, LOOKS, type Look } from './looks'
import { MARKS, markOf } from './marks'
import { isKind } from './vary'
import { wordsOf, type Words } from './words'

export const canAsk = (host: HostConnection): boolean => host.init.capabilities.includes('generate')

/** The most letters a wish may have; the box takes no more, and all of them are sent. */
export const MOST_ASKED = 4000

export type Refusal = { reason: string; message: string }
/** The host keeps no pictures, so none is drawn for a design. */
export const UNKEPT: Refusal = { reason: 'unkept', message: '' }
export type Asked<R> = { ok: true; value: R } | ({ ok: false } & Refusal)

async function ask(host: HostConnection, params: KitGenerateParams): Promise<Asked<KitGenerateResult>> {
  try {
    return { ok: true, value: (await host.peer.request('host/generate', params)) as KitGenerateResult }
  } catch (error) {
    return { ok: false, reason: hostRequestErrorReason(error) ?? 'failed', message: error instanceof Error ? error.message : String(error) }
  }
}

const UNREAD: Asked<never> = { ok: false, reason: 'unread', message: '' }

/** The first object in an answer, whatever the model wrote around it. */
export function objectIn(text: string): Record<string, unknown> | null {
  for (let start = text.indexOf('{'); start >= 0; start = text.indexOf('{', start + 1)) {
    let [depth, quoted] = [0, false]
    for (let at = start; at < text.length; at += 1) {
      const letter = text[at]
      if (quoted) {
        if (letter === '\\') at += 1
        else if (letter === '"') quoted = false
      } else if (letter === '"') quoted = true
      else if (letter === '{') depth += 1
      else if (letter === '}' && --depth === 0) {
        try {
          const read: unknown = JSON.parse(text.slice(start, at + 1))
          if (typeof read === 'object' && read !== null) return read as Record<string, unknown>
        } catch {
          // Not this one: perhaps the next.
        }
        break
      }
    }
  }
  return null
}

async function askForObject(host: HostConnection, purpose: KitGenerateParams['purpose'], system: string, user: string, temperature: number): Promise<Asked<Record<string, unknown>>> {
  const answer = await ask(host, { purpose, output: 'text', messages: [{ role: 'system', parts: [{ type: 'text', text: system }] }, { role: 'user', parts: [{ type: 'text', text: user }] }], options: { temperature } })
  if (!answer.ok) return answer
  const read = objectIn(answer.value.text ?? '')
  return read ? { ok: true, value: read } : UNREAD
}

const strings = (told: unknown): string[] => (Array.isArray(told) ? told.filter((one): one is string => typeof one === 'string') : [])
const lines = (all: readonly { id: string; about: string }[]): string => all.map(({ id, about }) => `- ${id}: ${about}`).join('\n')

/** Arrangements as a model is told of them: what for, and how many facts each has room for there. */
const ways = (all: readonly Arrangement[], kind: Kind | null): string =>
  all
    .map(({ id, kinds, details, about }) => {
      const room = kind ? details?.[kind] : kinds.map((its) => [its, details?.[its]].join(' ').trim()).join(', ')
      return `- ${id}${room === undefined ? '' : ` [${room}]`}: ${about}`
    })
    .join('\n')

const WORDS = `"words" holds the text of the design: "title" (required, short: at most 12 Chinese characters or 5 words, "\\n" only where a break reads well), and only where they help "kicker" (a small line above the title), "subtitle" (one short sentence), "details" (up to 4 short facts such as a date or a place; for a list 3 to 6 points), "action" (2 to 5 words on a button), "figure" (a price, a discount or a number, such as "5折" or "$29": only when it is the message itself and the title does not say it), "brand" (who it is from). Say each thing once. Never write emoji: the fonts have none.
Write in the language of the request. Never make up a fact: for a date, a place, a price or a contact that was not given, leave it out, or write what belongs there, such as "时间：待定" or "Date to come".`

const offered = (kind: Kind | null): readonly Arrangement[] => ARRANGEMENTS.filter(({ needs, kinds }) => needs !== 'picture' && (!kind || kinds.includes(kind)))

const MAKE = (kind: Kind | null): string => `You are a graphic designer. From one sentence you write the words of a design and choose how it is arranged and which colors it wears. Another program draws it.
Answer with one JSON object and nothing else:
{"kind":"poster","words":{"title":"","kicker":"","subtitle":"","details":[],"action":"","figure":"","brand":""},"picks":[{"arrangement":"","look":""}],"marks":[],"picture":""}
"kind" is one of ${KINDS.join(', ')}${kind ? `; here it is ${kind}` : ': what the person names, such as card for 名片, invitation for 请柬 or cover for 封面, and poster only when they name none'}. A cover says little: a title, a subtitle, at most 2 details. For a card, "title" is the name of the person, "subtitle" what they do, "brand" where they work, "details" how to reach them. For a logo, "title" is the name alone, "subtitle" a tagline of at most 8 Chinese characters or 4 words, and nothing else.
${WORDS}
"picks" are 4 choices that fit the subject, best first: each another look, and another arrangement as long as there are more that fit.
Arrangements, ${kind ? 'each with how many "details" it has room for' : 'each with the kinds it is for and how many "details" it has room for there: take only those for your kind'}. A "figure" takes the room of one more. Never pick one with less room than your words need.
${ways(offered(kind), kind)}
Looks:
${lines(LOOKS)}
${kind && kind !== 'logo' ? '' : `"marks", only for a logo: up to 4 that fit, best first:
${lines(MARKS.map(({ id, about }) => ({ id, about: about.en })))}
`}"picture": in English, one sentence describing a photograph or an illustration that would suit the design, without any words in it.`

export type Made = { kind: Kind; words: Words; picks: { arrangement: string; look: Look }[]; marks: string[]; picture: string }

export async function askToMake(host: HostConnection, wish: string, kind: Kind | null): Promise<Asked<Made>> {
  const answer = await askForObject(host, 'design.make', MAKE(kind), wish.slice(0, MOST_ASKED), 0.8)
  if (!answer.ok) return answer
  const { value } = answer
  const words = wordsOf(value.words)
  if (!words) return UNREAD
  const its = kind ?? (isKind(value.kind) ? value.kind : 'poster')
  const fitting = new Set(arrangementsFor(its, words, false).map(({ id }) => id))
  const picks = (Array.isArray(value.picks) ? value.picks : []).flatMap((pick: unknown) => {
    const { arrangement, look } = (pick ?? {}) as Record<string, unknown>
    const [way, wears] = [arrangementOf(arrangement), lookOf(look)]
    return way && wears && fitting.has(way.id) ? [{ arrangement: way.id, look: wears }] : []
  })
  const marks = strings(value.marks).filter((id) => markOf(id)).slice(0, 6)
  return { ok: true, value: { kind: its, words, picks: picks.slice(0, 4), marks, picture: typeof value.picture === 'string' ? value.picture.slice(0, 600) : '' } }
}

export type Told = { id: string; name: string; text: string; size: number }
export type Edits = {
  texts: { id: string; text: string }[]
  remove: string[]
  /** How many times as large the letters of a text are to be. */
  sizes: { id: string; by: number }[]
  /** A look by its name, or one with colors of its own. */
  look: Look | null
  arrangement: string | null
}

const EDIT = `You change a design as a person asks, in one step. You are given its texts, the arrangement choices and the looks.
Answer with one JSON object and nothing else, with only what has to change:
{"texts":[{"id":"t1","text":"new words"}],"remove":["t2"],"sizes":[{"id":"t1","by":1.3}],"look":"night","colors":{"paper":"#RRGGBB","ink":"#RRGGBB","main":"#RRGGBB","accent":"#RRGGBB","soft":"#RRGGBB"},"arrangement":"loud"}
"texts" gives a text other words, in the language it has unless another is asked for; keep them about as long. "remove" takes texts away. "sizes" makes letters larger or smaller, "by" from 0.4 to 2.5.
"look" is one of the looks by its id; "colors" is for colors no look has: "paper" is behind everything, "ink" the color of small words, "main" carries the design, "accent" is for small things, "soft" is a quiet area. Give one of the two, and only when colors are to change.
"arrangement" is one of the arrangements by its id, only when the person wants it laid out differently.
Change nothing that was not asked for. Never make up a fact. Never write emoji: the fonts have none.
Looks:
`

export async function askToEdit(host: HostConnection, wish: string, texts: readonly Told[], kind: Kind, words: Words, picture: boolean, colors: Look['colors'], now: Look): Promise<Asked<Edits>> {
  // Short names, so that no id is written wrong.
  const named = new Map(texts.map((text, at) => [`t${at + 1}`, text]))
  const fitting = arrangementsFor(kind, words, picture)
  const user = [
    `The texts:\n${[...named].map(([id, { name, text, size }]) => `${id} (${name}, ${Math.round(size)} high): ${JSON.stringify(text.slice(0, 400))}`).join('\n')}`,
    `The colors now: ${JSON.stringify(colors)}`,
    `What the person asks: ${wish.slice(0, MOST_ASKED)}`,
  ].join('\n\n')
  const answer = await askForObject(host, 'design.edit', `${EDIT}${lines(LOOKS)}\nArrangements:\n${lines(fitting)}`, user, 0.3)
  if (!answer.ok) return answer
  const { value } = answer
  const list = (told: unknown): Record<string, unknown>[] => (Array.isArray(told) ? told.filter((one): one is Record<string, unknown> => typeof one === 'object' && one !== null) : [])
  const known = (id: unknown): string | undefined => named.get(String(id))?.id
  const edits: Edits = {
    texts: list(value.texts).flatMap(({ id, text }) => {
      const its = known(id)
      return its && typeof text === 'string' && text.trim() ? [{ id: its, text: [...text.trim()].slice(0, 2000).join('') }] : []
    }),
    remove: strings(value.remove).flatMap((id) => known(id) ?? []),
    sizes: list(value.sizes).flatMap(({ id, by }) => {
      const its = known(id)
      return its && typeof by === 'number' && by >= 0.1 && by <= 10 && by !== 1 ? [{ id: its, by: Math.min(2.5, Math.max(0.4, by)) }] : []
    }),
    look: lookOf(value.look) ?? lookWith(now, value.colors),
    arrangement: fitting.some(({ id }) => id === value.arrangement) ? String(value.arrangement) : null,
  }
  return { ok: true, value: edits }
}

export const isEmpty = ({ texts, remove, sizes, look, arrangement }: Edits): boolean => !texts.length && !remove.length && !sizes.length && !look && !arrangement

export const REWRITES = ['other', 'shorter', 'stronger', 'translated'] as const
export type Rewrite = (typeof REWRITES)[number]
const REWRITE: Readonly<Record<Rewrite, string>> = {
  other: 'Say the same in other words.',
  shorter: 'Say it shorter, in about half the length.',
  stronger: 'Make it catch the eye: livelier and more concrete.',
  translated: 'Translate it: into English when it is Chinese, else into Chinese.',
}

/** Three ways to say a text; the person takes one of them, or none. */
export async function askToRewrite(host: HostConnection, how: Rewrite, text: string, around: string): Promise<Asked<string[]>> {
  const system = 'You write the words of posters and logos. Answer with one JSON object and nothing else: {"options":["","",""]}, three different answers, each about as long as the text unless asked otherwise, in the language of the text unless asked to translate. Keep names, dates, places, numbers and links as they are. No quotes around them, no explanation.'
  const answer = await askForObject(host, 'rewrite', system, `${REWRITE[how]}\n\nThe text: ${JSON.stringify(text.slice(0, 4000))}${around ? `\n\nThe rest of the design, only to know what it is about: ${around.slice(0, 1200)}` : ''}`, 0.9)
  if (!answer.ok) return answer
  const options = [...new Set(strings(answer.value.options).map((one) => one.trim()).filter((one) => one && one !== text.trim()))].slice(0, 3)
  return options.length ? { ok: true, value: options } : UNREAD
}

export type Drawn = { bytes: Uint8Array; mime: string }

/** A picture from a sentence, about as wide and high as `size`. */
export async function askForPicture(host: HostConnection, wish: string, size: { width: number; height: number }): Promise<Asked<Drawn>> {
  const share = size.width / size.height
  const asked = share > 1.2 ? '1536x1024' : share < 0.84 ? '1024x1536' : '1024x1024'
  const text = `${wish.slice(0, 2000)}\n\nA picture for a graphic design. No words, letters, logos or watermarks in it.`
  const answer = await ask(host, { purpose: 'design.picture', output: 'image', messages: [{ role: 'user', parts: [{ type: 'text', text }] }], options: { size: asked } })
  if (!answer.ok) return answer
  const { image } = answer.value
  return image?.bytes?.byteLength ? { ok: true, value: { bytes: new Uint8Array(image.bytes), mime: image.mime } } : UNREAD
}

