// Test the actual serializer and decoder without booting the editor or Tauri.
import {stripTypeScriptTypes} from 'node:module'
import {readFileSync,writeFileSync,mkdtempSync,rmSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {execFileSync} from 'node:child_process'
import assert from 'node:assert/strict'

const root=new URL('../upstream/tomo3d/apps/desktop/',import.meta.url)
function section(file,begin,end){
  const src=readFileSync(new URL(file,root),'utf8').replaceAll('\r\n','\n')
  const a=src.indexOf(begin), b=src.indexOf(end,a)
  assert.ok(a>=0 && b>a,'source boundary changed: '+file)
  return src.slice(a,b)
}
const encoder=section('src/render/nativeTrace.ts','type Color =','type Strip =')
const {renderPacket}=await import('data:text/javascript;base64,'+
  Buffer.from(stripTypeScriptTypes(encoder)).toString('base64'))
const decoder=section('src-tauri/src/render_trace.rs','struct Packet<','    fn render(')+'}\n'
const tmp=mkdtempSync(join(tmpdir(),'tomo-tr01-'))
try{
  const floats=(...values)=>new Float32Array(values)
  const sky=new Uint8Array([99,1,2,3,4,99]).subarray(1,5)
  const scene={params:new Float32Array(30),grading:new Float32Array(9),fixtures:floats(5),
    stride:1,sky,vertices:floats(-1,0,2),placements:floats(10),tiles:floats(20),
    emission:floats(30),atlas:new Uint8Array([7,8]),assetBase:9}
  const color={spp:16,transparent:true,denoise:true}
  const detail={layers:new Uint8Array([42]),settings:floats(0.5)}
  const guides={far:300,labels:new Uint32Array([0x123456]),segments:floats(1,2,3)}
  writeFileSync(join(tmp,'full'),renderPacket(70,scene,color,true,detail))
  writeFileSync(join(tmp,'reuse'),renderPacket(71,scene,guides,false,undefined,true))
  const params=new Float32Array(34)
  params[21]=100; params[22]=80; params.set([95,0,10,10],30)
  writeFileSync(join(tmp,'outside'),renderPacket(72,{...scene,params},color,false))
  const checks=readFileSync(new URL('./tr01-probe.rs',import.meta.url),'utf8')
  writeFileSync(join(tmp,'probe.rs'),decoder+checks)
  const binary=join(tmp,process.platform==='win32'?'probe.exe':'probe')
  execFileSync('rustc',['--edition=2021','probe.rs','-o',binary],{cwd:tmp,stdio:'inherit'})
  execFileSync(binary,[],{cwd:tmp,stdio:'inherit'})
}finally{
  rmSync(tmp,{recursive:true,force:true})
}
