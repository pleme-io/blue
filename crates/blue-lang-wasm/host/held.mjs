import { readFileSync } from 'node:fs';

const ex = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(process.argv[2])), {}).exports;
const send = (door, text) => {
  const bytes = new TextEncoder().encode(text);
  const at = ex.alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, at, bytes.length).set(bytes);
  const len = ex[door](at, bytes.length);
  ex.dealloc(at, bytes.length);
  const into = ex.alloc(len);
  ex.blue_last_answer(into);
  const answer = new TextDecoder().decode(new Uint8Array(ex.memory.buffer, into, len));
  ex.dealloc(into, len);
  return JSON.parse(answer);
};
const bundle = (entry) => JSON.stringify({ format: 'blue-source-bundle', version: 1, path: 'edge.b', entry, packages: {} });
const run = (args) => send('blue_run', JSON.stringify({ path: 'a.b', text: 'write_stdout(first(argv))\n', args, allow: [] })).stdout;

const cases = {
  'nothing is open at first': () => send('blue_ask', 'x').state === 'refused',
  'a program opens': () => send('blue_open', bundle('def answer(text)\n  "<#{text}>"\nend\n')).state === 'open',
  'each ask has its own answer': () => send('blue_ask', 'one').value === '<one>' && send('blue_ask', 'two').value === '<two>',
  'a text is never source': () => { const odd = '"\n#{1 + 1}\nend\\'; return send('blue_ask', odd).value === `<${odd}>`; },
  'a second run has its own arguments': () => run(['one']) === 'one' && run(['two']) === 'two',
  'a run leaves the open program open': () => send('blue_ask', 'still').value === '<still>',
  'memory does not grow with asks': () => {
    for (let i = 0; i < 200; i++) send('blue_ask', 'x'.repeat(1000));
    const before = ex.memory.buffer.byteLength;
    for (let i = 0; i < 5000; i++) send('blue_ask', 'x'.repeat(1000));
    return ex.memory.buffer.byteLength === before;
  },
  'a value one ask keeps is gone at the next': () => {
    send('blue_open', bundle('seen = cell("nobody")\n\ndef answer(text)\n  before = cell_get(seen)\n  cell_put(seen, text)\n  before\nend\n'));
    return send('blue_ask', 'one').value === 'nobody' && send('blue_ask', 'two').value === 'nobody';
  },
  'memory does not grow with asks that keep a value': () => {
    for (let i = 0; i < 50; i++) send('blue_ask', 'x'.repeat(1000));
    const before = ex.memory.buffer.byteLength;
    for (let i = 0; i < 300; i++) send('blue_ask', 'x'.repeat(1000));
    return ex.memory.buffer.byteLength === before;
  },
  'a function that counts starts again at the next ask': () => {
    send('blue_open', bundle('def counter()\n  n = 0\n  fn(_x)\n    set!(n, n + 1)\n    "#{n}"\n  end\nend\n\nbump = counter\n\ndef answer(text)\n  bump(text)\nend\n'));
    return send('blue_ask', 'one').value === '1' && send('blue_ask', 'two').value === '1';
  },
  'a program with no door is refused, and closes the last': () =>
    send('blue_open', bundle('def main()\n  1\nend\n')).state === 'refused' && send('blue_ask', 'x').state === 'refused',
};

let failed = 0;
for (const [name, holds] of Object.entries(cases)) {
  const ok = holds();
  if (!ok) failed += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}`);
}
console.log(failed === 0 ? 'ALL HELD CASES PASSED' : `${failed} FAILED`);
process.exitCode = failed === 0 ? 0 : 1;
