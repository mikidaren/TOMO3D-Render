// Prepare only the public test inputs in a NEW directory. Serve on loopback.
import {stripTypeScriptTypes} from 'node:module'
import {copyFileSync, mkdirSync, readFileSync, writeFileSync, existsSync} from 'node:fs'
import {join} from 'node:path'
import assert from 'node:assert/strict'

const [web, frames, dest, ...extra] = process.argv.slice(2)
assert.ok(web && frames && dest && !extra.length, 'stage-worker-check.mjs WEB FRAMES NEW_DIRECTORY')
const path = 'apps/desktop/src/render/trace.worker.ts'
const overlay = new URL('../candidate/' + path, import.meta.url)
const src = existsSync(overlay) ? overlay : new URL('../upstream/tomo3d/' + path, import.meta.url)
const worker = stripTypeScriptTypes(readFileSync(src, 'utf8'))
const cases = ['museum','living','curtain','night','garden','district']
const rows = readFileSync(join(frames,'frames.csv'),'utf8').trim().split(/\r?\n/).slice(1)
assert.deepEqual(rows.map(row => row.split(',')[0]), cases)
mkdirSync(dest)
writeFileSync(join(dest,'trace.worker.js'), worker)
copyFileSync(new URL('./worker-check.html',import.meta.url), join(dest,'index.html'))
for (const file of ['tomo_render.js','tomo_render_bg.wasm']) copyFileSync(join(web,file),join(dest,file))
for (const [i,name] of cases.entries()) {
  assert.deepEqual(rows[i].split(',').slice(1,4), ['192','128','16'])
  mkdirSync(join(dest,name))
  for (const key of ['geometry','placements','camera','fixtures','tiles','sky','atlas','native.rgba']) {
    copyFileSync(join(frames,name,key),join(dest,name,key))
  }
}
console.log('Prepared six Worker tests in',dest)
