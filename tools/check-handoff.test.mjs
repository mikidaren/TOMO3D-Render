import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { candidatePaths, installCandidate } from './render-overlay.mjs'
import test from 'node:test'
import assert from 'node:assert/strict'
import { check, readDocs } from './check-handoff.mjs'

test('current handoff', () => assert.ok(check(readDocs()) >= 11))
test('missing guidance', () => {
  const docs = readDocs()
  docs.delete('AGENTS.md')
  assert.throws(() => check(docs), /missing AGENTS/)
})
for (const [file, before, after, error] of [
  ['README.md','docs/STATUS.md','docs/status.md',/broken link/],
  ['ROADMAP.md','| #2 |','| #12 |',/invalid dependency/],
  ['ROADMAP.md','| #7、#8 |','| #7、#9 |',/invalid dependency/],
  ['ROADMAP.md','issues/12)','issues/10)',/issues\/10/]
]) test('reject ' + after, () => {
  const docs = readDocs()
  docs.set(file, docs.get(file).replace(before, after))
  assert.throws(() => check(docs), error)
})

const lock=JSON.parse(readFileSync(new URL('../upstream/render.lock.json',import.meta.url),'utf8'))
const trace='crates/tomo-render-gpu/src/trace/'
function scratch(t) {
  const dir=mkdtempSync(join(tmpdir(),'render-overlay-'))
  t.after(()=>rmSync(dir,{recursive:true,force:true}))
  return dir
}

test('assemble the actual candidate and refuse collisions with new Rust modules', t=>{
  const src=fileURLToPath(new URL('../candidate/',import.meta.url))
  const paths=candidatePaths(lock,src)
  const dest=scratch(t)
  for(const p of paths)mkdirSync(dirname(join(dest,p)),{recursive:true})
  writeFileSync(join(dest,trace+'mod.rs'),'old tracer')
  installCandidate(src,dest,paths)
  for(const p of paths)assert.deepEqual(readFileSync(join(dest,p)),readFileSync(join(src,p)))
  for(const name of ['direct.rs','sky.rs','exposure.rs']){
    const p=trace+name
    assert.ok(paths.includes(p),p)
    writeFileSync(join(dest,p),'host owned')
    assert.throws(()=>installCandidate(src,dest,[p]),{code:'EEXIST'})
    assert.equal(readFileSync(join(dest,p),'utf8'),'host owned')
  }
})

test('reject undeclared siblings, wrong directories and non-source replacements', t=>{
  for(const p of [trace+'other.rs','apps/desktop/src/direct.rs',trace+'sky.ts','crates/tomo-render-gpu/Cargo.toml']){
    const dir=scratch(t)
    mkdirSync(dirname(join(dir,p)),{recursive:true})
    writeFileSync(join(dir,p),'unapproved')
    assert.throws(()=>candidatePaths(lock,dir),/unexpected replacement/)
  }
  assert.throws(()=>candidatePaths(lock,scratch(t)),/empty candidate/)
})
