// Browser compatibility test only. Scene construction and readback use the public WASM API.
const check = (ok, note) => { if (!ok) throw new Error(note) }
const results = {browser:navigator.userAgent, dpr:devicePixelRatio, cases:[], timings:[], frames:{}}
const failures = []
const identity = [1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]
const red = [150,0,0,255], blue = [0,0,150,255]
const empty = new Uint8Array()
const tile = new Float32Array(13)
tile.fill(1,10)
const triangle = (x,metal) => new Float32Array([[-1,-1],[3,-1],[-1,3]].flatMap(([u,v])=>
  [u+x,v,.5, 0,0,1, metal,metal,metal,1, metal,.09]))
const emission = new Float32Array([4,0,0])
const noLight = new Float32Array(3)
const capture = document.createElement('canvas')
const ctx = capture.getContext('2d',{willReadFrequently:true})
function read(canvas) {
  check(canvas.width===8 && canvas.height===8,'expected 8x8 canvas')
  capture.width=8
  capture.height=8
  ctx.drawImage(canvas,0,0)
  const pixels=ctx.getImageData(0,0,8,8).data
  check(pixels.every((v,i)=>i%4!==3 || v===255),'non-opaque output')
  return pixels
}
function error(a,b,margin) {
  let max=0, sum=0, n=0
  for(let y=margin;y<8-margin;y++) for(let x=margin;x<8-margin;x++) for(let c=0;c<3;c++) {
    const i=(8*y+x)*4+c, delta=Math.abs(a[i]-b[i])
    max=Math.max(max,delta)
    sum+=delta
    n++
  }
  return {max,mae:sum/n}
}
async function setup(id) {
  const module=await import('/'+id+'/tomo_render_gpu.js')
  await module.default()
  const canvas=document.createElement('canvas')
  canvas.width=canvas.height=8
  const gpu=await module.open(canvas,false)
  const gl=canvas.getContext('webgl2')
  check(gl,'no WebGL2')
  const info=gl.getExtension('WEBGL_debug_renderer_info')
  results[id]=info?gl.getParameter(info.UNMASKED_RENDERER_WEBGL):gl.getParameter(gl.RENDERER)
  gpu.set_shadow_resolution(256)
  gpu.grade(new Float32Array([1,1,1,0,1,1,0,0]))
  const sky=rgba=>gpu.environment(1,1,new Uint8Array(rgba),empty,0)
  const data=new Float32Array(60)
  data.set(identity);data.set(identity,16);data.set(identity,32)
  data.set([0,0,2,1, 0,0,1,1, 8,8,1,1],48)
  const draw=(n,shift=0,moving=false,w=8)=>{
    if(canvas.width!==w)canvas.width=w
    data[12]=shift
    data[28]=-shift
    data[55]=mode==='reflection'?0:1
    data[56]=w
    data[59]=1/n
    gpu.draw(w,8,data,moving,0,1)
  }
  let mode
  function run(test,reset) {
    mode=test
    const reflector=test==='reflection', occluder=['patch','motion','stop'].includes(test)
    sky(reflector||test==='sky'?red:blue)
    const verts=reflector||occluder?triangle(0,Number(reflector)):new Float32Array()
    gpu.upload(verts,verts.length/12,tile,occluder?emission:noLight,empty,empty,new Float32Array())
    for(let i=1;i<=3;i++)draw(i,0,test==='stop',test==='resize'?12:8)
    if(test==='resize')check(gl.drawingBufferWidth===12,'resize control failed')
    const old=test==='resize'?null:read(canvas)
    if(test==='sky'||reflector)sky(blue)
    if(test==='patch')gpu.patch_upload(triangle(8,0),3,tile,emission,new Float32Array(),new Uint32Array([0,3]))
    const frames=[]
    for(let i=1;i<=16;i++){
      draw(reset?i:i+3,['motion','stop'].includes(test)?8:0,test==='motion')
      if(i===1||i===16){
        frames.push(read(canvas))
        results.frames[[id,test,reset?'reset':'continue',i].join('-')]=capture.toDataURL('image/png')
      }
    }
    return {old,frames}
  }
  function jitter(){
    // A fixed edge crosses one pixel under subpixel shifts. Resetting on every
    // matrix change would discard half the samples, even without stale colour.
    mode='jitter'
    sky(blue)
    gpu.upload(triangle(1,0),3,tile,emission,empty,empty,new Float32Array())
    draw(1,-.18)
    const left=read(canvas)
    draw(1,.18)
    const right=read(canvas)
    for(let i=1;i<=16;i++)draw(i,i%2?-.18:.18)
    const average=read(canvas)
    results.frames[id+'-jitter']=capture.toDataURL('image/png')
    const fromLeft=error(average,left,0), fromRight=error(average,right,0)
    results[id+'Jitter']={fromLeft,fromRight}
    if(Math.min(fromLeft.max,fromRight.max)<16)failures.push(id+' jitter did not accumulate')
    return average
  }
  function measure(){
    const t=performance.now()
    for(let i=1;i<=16;i++)draw(i)
    read(canvas)
    return performance.now()-t
  }
  return {id,run,jitter,measure,close:()=>gpu.free()}
}

async function main(){
  check(devicePixelRatio===1,'DPR changed')
  const a=await setup('original'), b=await setup('candidate')
  results.jitter=error(a.jitter(),b.jitter(),0)
  if(results.jitter.max>2)failures.push('candidate jitter differs from original')
  for(const mode of ['static','resize','motion','stop','patch','sky','reflection']){
    const margin=['static','resize','sky'].includes(mode)?0:2
    const expected=a.run(mode,true)
    for(const target of [a,b]){
      const reset=target===a?expected:target.run(mode,true)
      const test=target.run(mode,false)
      const delta=test.frames.map((frame,i)=>error(frame,expected.frames[i],margin))
      const diff=reset.frames.map((frame,i)=>error(frame,expected.frames[i],margin))
      const contrast=test.old?error(test.old,expected.frames[0],margin).max:Math.max(...expected.frames[0].filter((v,i)=>i%4!==3))
      const record={mode,id:target.id,contrast,delta,diff}
      results.cases.push(record)
      if(mode!=='static' && contrast<64)failures.push(mode+' missing control contrast')
      if(diff.some(x=>x.max>2))failures.push(mode+' explicit reset changed')
      if(target===b||mode==='static'){
        if(delta.some(x=>x.max>2))failures.push(mode+' '+target.id+' stale colour')
      }else if(delta[0].max<16)failures.push(mode+' missing original counterexample')
    }
  }
  for(const target of [a,b])target.measure()
  for(let cycle=0;cycle<3;cycle++) for(const target of [a,b,b,a]){
    results.timings.push({id:target.id,ms:target.measure()})
  }
  a.close();b.close()
}
try { await main() } catch(e) { failures.push(String(e),e.stack) }
await fetch('/result',{method:'POST',body:JSON.stringify({...results,failures})})
