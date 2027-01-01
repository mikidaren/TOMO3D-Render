// Rebuild or verify the immutable source snapshot using stock Git and Node.
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {readFileSync,writeFileSync,existsSync,mkdirSync,readdirSync} from 'node:fs'
import {resolve,dirname,relative,sep,posix} from 'node:path'
import {fileURLToPath} from 'node:url'
import assert from 'node:assert/strict'

const root=fileURLToPath(new URL('../',import.meta.url))
const dest=resolve(root,'upstream/tomo3d')
const manifest=resolve(root,'upstream/render.lock.json')
const revision='d3e05ed3216004794af47b2a43d04596b2a7e210'
const origin='https://github.com/mikidaren/TOMO3D'
const group=p=>{
  if(/^crates\/tomo-render-gpu\//.test(p))return 'gpu-trace'
  if(/^apps\/desktop\/src\/render\//.test(p))return 'studio'
  if(/^apps\/desktop\/src\/(tomoAsset|materials|scenes)\//.test(p))return 'authoring'
  if(/^apps\/desktop\/public\/(finishes|hdri|tomo-assets)\//.test(p))return 'assets'
  if(/^apps\/desktop\/src\/viewport\//.test(p))return 'viewport'
  if(/^crates\/(tomo-cli\/src\/native_asset_cli|tomo-geom\/src\/solar_and_data_v9|tomo-nurbs\/src\/brep\/v2\/projection_shadow)\.rs$/.test(p))return 'host'
  if(/^crates\/tomo-cli\/(Cargo\.toml|src\/(render[./]|scene[./]|animate\.rs|main\.rs)|.*(studio|render|material|camera|light|sky|trace|shadow|environment))/i.test(p))return 'cli'
  if(/^apps\/desktop\/src-tauri\/(Cargo.*|capabilities\/|src\/(lib|main|render_trace)\.rs|build\.rs|tauri\.conf\.json)/.test(p))return 'native'
  if(/^apps\/desktop\/(src\/(styles\/|styles\.css|App\.tsx|main\.tsx|types\/|i18n\/|product-env\.d\.ts|nativeRhino\.d\.ts)|index\.html|package(-lock)?\.json|tsconfig\.json|vite\.config\.ts|scripts\/(build-render|wasmFingerprint)\.mjs)/.test(p))return 'integration'
  if(/^(LICENSE.*|THIRD_PARTY_NOTICES\.md|Cargo\.(toml|lock)|docs\/RENDER-.*|bench\/pack10_large_render\.py)$/.test(p))return 'reference'
  if(/^apps\/desktop\/(src|proofs)\/.*(material|render|finish|camera|sunStudy|sketchupEnvironment|photometr|viewport|namedviews|hdri|tomoasset|scienceassets|lighteditor|solarpanel|weather|shader|atmosphere|shadow|gpu|skybox|texture|pathtrac|studio)/i.test(p))return 'host'
}
function git(source,args,input){
  return execFileSync('git',['-c','safe.directory='+source.split(sep).join('/'),'-C',source,...args],{input,maxBuffer:256*1024*1024})
}
function inventory(source){
  const records=git(source,['ls-tree','-rz',revision]).toString().split('\0').filter(Boolean)
  const refs=new Set(git(source,['grep','-IlzE','(/render/|/tomoAsset|/scenes/|/materials/|tomo.render.gpu|render_trace|RenderPane|render::|renderMode|RenderSettings|/render["\x27]|build-render|path.trac|/viewport/hdri|tomo_render|tomo-render|trace.worker|/selectedRender|/nativeMaterials|/sceneAtmosphere|/materialCatalog|/sketchUpMaterial|/useSketchUpMaterialView|/Viewport3D|/NamedViewsPopover|/SketchUpMaterials|/render\\.css|/render\\.js|/finishes/|/hdri/|/tomo-assets/)',revision,'--','*.ts','*.tsx','*.rs','*.mjs','*.css','*.yml','*.toml','*.cjs','*.html']).toString().split('\0').map(p=>p.slice(revision.length+1)))
  const files=[]
  for(const record of records){
    const [meta,path]=record.split('\t')
    const category=group(path) || (refs.has(path)&&!path.startsWith('examples/')?'host':null)
    if(!category)continue
    const [mode,type,oid]=meta.split(' ')
    assert.equal(type,'blob')
    assert.match(mode,/^100(644|755)$/)
    files.push({path,oid,mode,category})
  }
  // Include immediate host imports from the functional renderer, asset editors
  // and viewport. Keep their own editor dependencies in the pinned host.
  const paths=new Map(records.map(row=>row.split('\t').reverse()))
  const selected=new Set(files.map(f=>f.path))
  const inputs=files.filter(f=>['studio','authoring','viewport'].includes(f.category)&&/\.tsx?$/.test(f.path))
  const raw=git(source,['cat-file','--batch'],inputs.map(f=>f.oid+'\n').join(''))
  let start=0
  for(const f of inputs){
    const end=raw.indexOf(10,start)
    const size=Number(raw.toString('ascii',start,end).split(' ')[2])
    const code=raw.toString('utf8',end+1,end+1+size)
    start=end+size+2
    for(const [,spec] of code.matchAll(/(?:from\s*|import\s*\(?\s*|new URL\(\s*)["'](\.[^"']+)["']/g)){
      const stem=posix.join(posix.dirname(f.path),spec)
      const path=['','.ts','.tsx','/index.ts','/index.tsx','.js'].map(s=>stem+s).find(p=>paths.has(p))
      if(!path||selected.has(path))continue
      const [mode,type,oid]=paths.get(path).split(' ')
      assert.equal(type,'blob')
      assert.equal(mode,'100644')
      selected.add(path)
      files.push({path,mode,oid,category:'host-import'})
    }
  }
  return {origin,revision,files}
}
const [action,arg]=process.argv.slice(2)
assert.ok(['import','verify'].includes(action),'import SOURCE or verify [SOURCE]')
const source=arg&&resolve(arg)
if(action==='import'){
  assert.ok(source&&!existsSync(dest)&&!existsSync(manifest),'use a clean destination')
  const lock=inventory(source)
  const bytes=git(source,['cat-file','--batch'],lock.files.map(f=>f.oid+'\n').join(''))
  let start=0
  for(const f of lock.files){
    const end=bytes.indexOf(10,start)
    const [id,type,size]=bytes.toString('ascii',start,end).split(' ')
    assert.equal(id,f.oid)
    assert.equal(type,'blob')
    start=end+1
    const path=resolve(dest,f.path)
    assert.ok(path.startsWith(dest+sep))
    mkdirSync(dirname(path),{recursive:true})
    writeFileSync(path,bytes.subarray(start,start+Number(size)),{flag:'wx',mode:parseInt(f.mode,8)})
    start+=Number(size)+1
  }
  writeFileSync(manifest,JSON.stringify(lock,null,2)+'\n',{flag:'wx'})
}
const lock=JSON.parse(readFileSync(manifest,'utf8'))
assert.equal(lock.origin,origin)
assert.equal(lock.revision,revision)
if(source)assert.deepEqual(lock,inventory(source))
function list(dir){
  return readdirSync(dir,{withFileTypes:true}).flatMap(e=>{
    const path=resolve(dir,e.name)
    assert.ok(!e.isSymbolicLink(),e.name)
    if(e.isDirectory())return list(path)
    return [relative(dest,path).split(sep).join('/')]
  })
}
assert.deepEqual(list(dest).sort(),lock.files.map(f=>f.path).sort())
const counts={}
let total=0
for(const {path,oid,category} of lock.files){
  const bytes=readFileSync(resolve(dest,path))
  const actual=createHash('sha1').update('blob '+bytes.length+'\0').update(bytes).digest('hex')
  assert.equal(actual,oid,path)
  total+=bytes.length
  counts[category]=(counts[category]||0)+1
}
console.log(revision,lock.files.length,'blobs',total,'bytes',counts)
