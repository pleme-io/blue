import { readFileSync, writeFileSync } from 'node:fs';
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';

const STACK_MB = 512;

function parse(argv) {
  const [module, ...rest] = argv;
  const out = { module, receipt: null, allow: [], stackMb: STACK_MB };
  while (['--door-receipt', '--allow', '--stack-mb'].includes(rest[0])) {
    const flag = rest.shift();
    const value = rest.shift();
    if (flag === '--door-receipt') out.receipt = value;
    else if (flag === '--allow') out.allow.push(value);
    else out.stackMb = Number(value);
  }
  out.program = rest.shift();
  if (rest[0] === '--') rest.shift();
  out.args = rest;
  return out;
}

function answer(request) {
  const ex = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(request.module)), {}).exports;
  const bytes = new TextEncoder().encode(JSON.stringify({
    path: request.program,
    text: readFileSync(request.program, 'utf8'),
    args: request.args,
    allow: request.allow,
  }));
  const at = ex.alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, at, bytes.length).set(bytes);
  const len = ex.blue_run(at, bytes.length);
  ex.dealloc(at, bytes.length);
  const into = ex.alloc(len);
  ex.blue_last_answer(into);
  const text = new TextDecoder().decode(new Uint8Array(ex.memory.buffer, into, len));
  ex.dealloc(into, len);
  return JSON.parse(text);
}

if (!isMainThread) {
  let out;
  try {
    out = answer(workerData);
  } catch (e) {
    out = { stdout: '', stderr: `run.mjs: the engine stopped the program: ${e}\n`, exit: 70 };
  }
  parentPort.postMessage(out);
} else {
  const request = parse(process.argv.slice(2));
  if (!request.module || !request.program || !(request.stackMb > 0)) {
    process.stderr.write('run.mjs: MODULE [--door-receipt PATH] [--allow CAP]... [--stack-mb N] PROGRAM [-- ARGS]\n');
    process.exit(64);
  }
  if (request.receipt) {
    writeFileSync(request.receipt, JSON.stringify({
      constructs: [],
      door: 'wasm',
      format: 'blue-door',
      version: 1,
      why: 'blue-lang-wasm, the whole pipeline compiled to wasm32-unknown-unknown with no imports, run by a JavaScript engine',
    }));
  }
  const worker = new Worker(new URL(import.meta.url), {
    workerData: request,
    resourceLimits: { stackSizeMb: request.stackMb },
  });
  worker.once('message', (out) => {
    process.stdout.write(out.stdout);
    process.stderr.write(out.stderr);
    process.exitCode = out.exit;
  });
  worker.once('error', (e) => {
    process.stderr.write(`run.mjs: the engine stopped the program: ${e}\n`);
    process.exitCode = 70;
  });
}
