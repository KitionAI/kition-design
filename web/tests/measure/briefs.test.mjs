// A person supplies a matching image for a brief with picture: true.
// Only the prompt and that image go to the model in a manual run.
import assert from 'node:assert/strict'
import test from 'node:test'
import briefs from './briefs.json' with { type: 'json' }

test('the public set has forty distinct briefs split evenly between English and Chinese', () => {
  assert.equal(briefs.length, 40)
  assert.equal(new Set(briefs.map(({ id }) => id)).size, 40)
  assert.equal(new Set(briefs.map(({ prompt }) => prompt)).size, 40)
  for (const language of ['en', 'zh']) {
    const group = briefs.filter((one) => one.language === language)
    assert.equal(group.length, 20)
    assert.ok(group.some(({ picture }) => picture))
  }
  const counts = { poster: 10, post: 10, cover: 8, invitation: 6, card: 3, logo: 3 }
  for (const [kind, count] of Object.entries(counts)) {
    assert.equal(briefs.filter((one) => one.kind === kind).length, count, kind)
  }
})

test('each brief asks for its page size and quotes every piece of copy exactly once', () => {
  for (const { id, language, prompt, width, height, words } of briefs) {
    assert.ok(id.trim())
    assert.equal(/\p{Script=Han}/u.test(prompt), language === 'zh', id)
    assert.deepEqual(prompt.match(/\d+×\d+/g), [`${width}×${height}`], id)
    for (const domain of prompt.match(/[a-z]+\.[a-z]+/gi) ?? []) assert.equal(domain, 'example.com', id)
    assert.ok(words.length > 0 && words.every((word) => word.trim()), id)
    assert.equal(new Set(words).size, words.length, id)
    assert.deepEqual(Array.from(prompt.matchAll(/“([^”]+)”/gu), (match) => match[1]), words, id)
  }
})
