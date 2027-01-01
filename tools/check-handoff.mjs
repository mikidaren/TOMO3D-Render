import { readFileSync } from 'node:fs'
import { posix } from 'node:path'
import { pathToFileURL } from 'node:url'
import assert from 'node:assert/strict'

export const required = ['MIGRATION.md', 'upstream/tomo3d/LICENSE-COMMERCIAL.md', 'upstream/tomo3d/THIRD_PARTY_NOTICES.md','README.md', 'AGENTS.md', 'ARCHITECTURE.md', 'ROADMAP.md',
  'docs/STATUS.md', 'docs/DOT-PLAYBOOK.md', 'docs/REQUIREMENTS.md', 'docs/ACCEPTANCE.md']
export function readDocs() {
  return new Map(required.map(p => [p, readFileSync(new URL('../' + p, import.meta.url), 'utf8')]))
}
export function check(docs) {
  for (const p of required) assert.ok(docs.get(p)?.trim(), 'missing ' + p)
  for (const [p, body] of docs) {
    for (const [, target] of body.matchAll(/\]\(([^)#:\s]+\.md)(?:#[^)]*)?\)/g)) {
      assert.ok(docs.has(posix.join(posix.dirname(p), target)), p + ' broken link ' + target)
    }
  }
  const seen = new Set()
  const stages = new Set()
  for (const row of docs.get('ROADMAP.md').split(/\r?\n/).filter(s => s.startsWith('| [#'))) {
    const [, task, stage, owner, deps] = row.split('|').map(s => s.trim())
    const id = task.match(/^\[#(\d+)\]/)?.[1]
    const m = stage.match(/^\[R([1-6])\]/)?.[1]
    const base = 'https://github.com/mikidaren/TOMO3D-Render/'
    assert.ok(id && !seen.has(id) && task.startsWith('[#'+id+']('+base+'issues/'+id+') '), task)
    assert.ok(m && stage === '[R'+m+']('+base+'milestone/'+m+')', stage)
    assert.match(owner, /^A[1-6]$/)
    if (id === '2') assert.equal(deps, '无')
    else for (const dep of deps.split('、')) {
      assert.ok(/^#\d+$/.test(dep) && seen.has(dep.slice(1)), 'invalid dependency ' + dep)
    }
    seen.add(id)
    stages.add(m)
  }
  for (let i=2; i<=12; i++) assert.ok(seen.has(String(i)), 'missing issue ' + i)
  assert.equal(stages.size, 6)
  return seen.size
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log('Checked roadmap tasks:', check(readDocs()))
}
