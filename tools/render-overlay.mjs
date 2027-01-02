import { constants, copyFileSync, lstatSync, readdirSync } from 'node:fs'
import { join, resolve } from 'node:path'
import assert from 'node:assert/strict'

// Candidate-only siblings of the frozen tracer. No wildcard for new host paths.
const added = new Set(['direct.rs','sky.rs','exposure.rs'].map(name =>
  'crates/tomo-render-gpu/src/trace/' + name
))

export function candidatePaths(lock, overlay) {
  const allowed=new Set(lock.files.filter(f=>
    ['gpu-trace','studio','authoring'].includes(f.category) ||
    /^crates\/tomo-cli\/src\/render[./]/.test(f.path) ||
    f.path==='apps/desktop/src-tauri/src/render_trace.rs'
  ).map(f=>f.path))
  const changes=[]
  function scan(dir,prefix=''){
    assert.ok(lstatSync(dir).isDirectory(),'no symlink roots')
    for(const entry of readdirSync(dir,{withFileTypes:true})){
      const path=prefix+entry.name
      if(entry.isDirectory())scan(join(dir,entry.name),path+'/')
      else {
        assert.ok(entry.isFile() && (allowed.has(path) || added.has(path)) && /\.(rs|wgsl|ts|tsx|css)$/.test(path),'unexpected replacement '+path)
        changes.push(path)
      }
    }
  }
  scan(resolve(overlay))
  assert.ok(changes.length,'empty candidate')
  return changes
}

export function installCandidate(overlay, dest, changes) {
  for (const path of changes) {
    // A pinned host that already owns a new name must never be overwritten.
    copyFileSync(join(overlay,path),join(dest,path),added.has(path) ? constants.COPYFILE_EXCL : 0)
  }
}
