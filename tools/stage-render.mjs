// Assemble into a NEW directory. Never check out over a developer's host.
import { execFileSync } from 'node:child_process'
import { readFileSync, mkdirSync, mkdtempSync, copyFileSync, rmSync, lstatSync, readdirSync } from 'node:fs'
import { resolve, join, sep } from 'node:path'
import { tmpdir } from 'node:os'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'

const root=fileURLToPath(new URL('../',import.meta.url))
const [host,output,overlay,...extra]=process.argv.slice(2)
assert.ok(host && output && !extra.length,'stage-render.mjs SOURCE NEW_DIRECTORY [CANDIDATE_DIRECTORY]')
const src=resolve(host), dest=resolve(output)
const lock=JSON.parse(readFileSync(join(root,'upstream/render.lock.json'),'utf8'))
execFileSync(process.execPath,[join(root,'tools/render-baseline.mjs'),'verify',src],{stdio:'inherit'})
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
      assert.ok(entry.isFile() && allowed.has(path) && /\.(rs|wgsl|ts|tsx|css)$/.test(path),'unexpected replacement '+path)
      changes.push(path)
    }
  }
}
if(overlay){
  scan(resolve(overlay))
  assert.ok(changes.length,'empty candidate')
}
for (const dir of [root,src,...(overlay?[resolve(overlay)]:[])]) {
  assert.ok(dest!==dir&&!dest.startsWith(dir+sep),'use a separate destination')
}
mkdirSync(dest)
const scratch=mkdtempSync(join(tmpdir(),'tomo-stage-'))
try {
  const archive=join(scratch,'host.tar')
  execFileSync('git',['-c','safe.directory='+src.split(sep).join('/'),'-c','core.autocrlf=false','-C',src,'archive','--format=tar','--output='+archive,lock.revision])
  execFileSync('tar',['-xf',archive,'-C',dest])
  for(const {path,oid} of lock.files){
    const outputPath=join(dest,path)
    const hostBytes=readFileSync(outputPath)
    assert.equal(createHash('sha1').update('blob '+hostBytes.length+'\0').update(hostBytes).digest('hex'),oid,path)
    copyFileSync(join(root,'upstream/tomo3d',path),outputPath)
  }
  for(const path of changes)copyFileSync(join(overlay,path),join(dest,path))
  console.log('Prepared',lock.revision,'with',changes.length,'candidate files. No host edits.')
} finally {
  rmSync(scratch,{recursive:true,force:true})
}
