import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import assert from 'node:assert/strict'

export function signatures(declarations){
  const source=declarations.replace(/\/\*[\s\S]*?\*\//g,'').replace(/\/\/[^\n]*/g,'')
  const entries={}
  for(const name of ['Renderer','Still']){
    const found=source.match(new RegExp('export class '+name+'\\s*\\{([^}]*)\\}'))
    assert.ok(found,'missing '+name)
    for(const statement of found[1].split(';')){
      const row=statement.trim().replace(/\s+/g,' ')
      if(!row||row.startsWith('private '))continue
      const key=name+'.'+row.split('(')[0]
      assert.ok(!Object.hasOwn(entries,key),'ambiguous '+key)
      entries[key]=row
    }
  }
  entries.open=source.match(/export function open\([^;]+/s)?.[0]?.replace(/\s+/g,' ')
  assert.ok(entries.open,'missing open')
  return entries
}
export function check(declarations){
  const baseline=JSON.parse(readFileSync(new URL('../contracts/wasm-api.json',import.meta.url)))
  const actual=signatures(declarations)
  for(const [name,expected] of Object.entries(baseline))assert.equal(actual[name],expected,name)
  return Object.keys(baseline).length
}
if(process.argv[1]===fileURLToPath(import.meta.url)){
  const source=readFileSync(process.argv[2],'utf8')
  console.log(check(source),'original declarations preserved')
  for(const method of ['draw','patch_upload','strip','view_factors','open']){
    const broken=source.replace(new RegExp('\\b'+method+'\\('),'removed(')
    assert.throws(()=>check(broken),method+' regression was not detected')
  }
  console.log('5 incompatible edits rejected')
}
