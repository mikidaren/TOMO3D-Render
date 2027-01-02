// Node 22+, generated web bindings in ROOT/{original,candidate}. No production host.
import {createServer} from 'node:http'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {readFileSync,writeFileSync,mkdirSync,mkdtempSync} from 'node:fs'
import {rm} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import assert from 'node:assert/strict'

const [root,out]=process.argv.slice(2)
assert.ok(root&&out,'node tools/history-browser.mjs BINDINGS_ROOT OUTPUT')
const files=new Map([
  ['/',['text/html','<!doctype html><meta charset=utf-8><script type=module src="/run.js"></script>']],
  ['/run.js',['text/javascript',readFileSync(new URL('./history-readback.mjs',import.meta.url))]]
])
for(const id of ['original','candidate']){
  for(const name of ['tomo_render_gpu.js','tomo_render_gpu_bg.wasm']){
    files.set('/'+id+'/'+name,[name.endsWith('.js')?'text/javascript':'application/wasm',readFileSync(join(root,id,name))])
  }
}
mkdirSync(out,{recursive:true})
const profile=mkdtempSync(join(tmpdir(),'history-browser-'))
const {promise,resolve,reject}=Promise.withResolvers()
const server=createServer(async (req,res)=>{
  try {
    if(req.method==='POST'&&req.url==='/result'&&req.headers.origin===origin){
      let data=''
      for await(const chunk of req){
        data+=chunk
        assert.ok(data.length<2_000_000)
      }
      const result=JSON.parse(data)
      res.end('ok')
      resolve(result)
      return
    }
    const file=files.get(req.url)
    if(!file){res.writeHead(404).end();return}
    res.writeHead(200,{'content-type':file[0],'cache-control':'no-store'}).end(file[1])
  }catch(error){res.writeHead(500).end();reject(error)}
})
server.listen(0,'127.0.0.1')
await once(server,'listening')
const origin='http://127.0.0.1:'+server.address().port
const chrome=spawn(process.env.CHROME||'google-chrome',[
  '--headless=new','--no-first-run','--disable-background-networking',
  '--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader',
  '--force-device-scale-factor=1','--user-data-dir='+profile,origin
],{stdio:'inherit'})
const timeout=setTimeout(()=>reject(new Error('browser timeout')),120000)
chrome.on('error',reject)
chrome.on('exit',code=>reject(new Error('browser exited '+code)))
try {
  const report=await promise
  for(const [key,data] of Object.entries(report.frames)){
    assert.match(key,/^[a-z0-9-]+$/)
    assert.ok(data.startsWith('data:image/png;base64,'))
    writeFileSync(join(out,key+'.png'),Buffer.from(data.split(',')[1],'base64'))
  }
  delete report.frames
  writeFileSync(join(out,'readback.json'),JSON.stringify(report,null,2))
  console.log(report.browser,report.original,report.candidate)
  for(const c of report.cases)console.log('readback',JSON.stringify(c))
  console.log('jitter',JSON.stringify([report.originalJitter,report.candidateJitter,report.jitter]))
  console.log('failures',report.failures)
  assert.deepEqual(report.failures,[])
  assert.equal(report.cases.length,14)
  for(const id of ['original','candidate']){
    const ms=report.timings.filter(t=>t.id===id).map(t=>t.ms).sort((a,b)=>a-b)
    assert.equal(ms.length,6)
    console.log('timing',id,'median',(ms[2]+ms[3])/2,'p95',ms[5],ms)
  }
}catch(error){
  writeFileSync(join(out,'failure.txt'),String(error.stack||error))
  throw error
}finally{
  clearTimeout(timeout)
  server.close()
  if(chrome.pid&&chrome.exitCode===null){
    const closed=once(chrome,'close')
    chrome.kill()
    await closed
  }
  // Chrome helpers can finish writing Default after the parent closes.
  // Retry transient directory races for at most 10 retries, then fail CI.
  await rm(profile,{recursive:true,force:true,maxRetries:10,retryDelay:150})
}
