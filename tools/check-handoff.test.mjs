import test from 'node:test'
import assert from 'node:assert/strict'
import { check, readDocs } from './check-handoff.mjs'

test('current handoff', () => assert.ok(check(readDocs()) >= 12))
test('missing guidance', () => {
  const docs = readDocs()
  docs.delete('AGENTS.md')
  assert.throws(() => check(docs), /missing AGENTS/)
})
for (const [file, before, after, error] of [
  ['README.md','docs/STATUS.md','docs/status.md',/broken link/],
  ['ROADMAP.md','| #13 |','| #12 |',/invalid dependency/],
  ['ROADMAP.md','| #7、#8 |','| #7、#9 |',/invalid dependency/],
  ['ROADMAP.md','issues/12)','issues/10)',/issues\/10/]
]) test('reject ' + after, () => {
  const docs = readDocs()
  docs.set(file, docs.get(file).replace(before, after))
  assert.throws(() => check(docs), error)
})
