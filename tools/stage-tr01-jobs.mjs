// Run the real Rust TR01 queue, decoder and existing host tests without a GUI.
// The caller supplies a fresh isolated crate via the destination test file.
import {readFileSync, writeFileSync} from 'node:fs'
import assert from 'node:assert/strict'

const source = readFileSync(new URL('../candidate/apps/desktop/src-tauri/src/render_trace.rs', import.meta.url), 'utf8').replaceAll('\r\n','\n')
const shell = source.indexOf('pub fn on_window_event')
const tests = source.indexOf('#[cfg(test)]\nmod tests')
assert.ok(shell > source.indexOf('impl Jobs {') && tests > shell && shell > 0)
const job = source.slice(0, shell).replace(/^use tauri::.*\n/gm, '') + source.slice(tests)
assert.ok(job.includes('impl Jobs {') && job.includes('fn partial_numeric_words_are_rejected_before_job_creation'))
writeFileSync(process.argv[2], job, {flag:'wx'})
