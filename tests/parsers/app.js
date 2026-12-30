// What Node applications see. Reads and writes the same as engine/examples/bodies.rs,
// but characters are characters. One line: an object with one entry per parser.
const Busboy = require('busboy');
const FastifyBusboy = require('@fastify/busboy');

function busboy(make, kind, body) {
  return new Promise((done) => {
    const out = { fields: [], files: [] };
    let over = false;
    // What came before an error has already reached the application.
    const end = () => { if (!over) { over = true; clearTimeout(timer); done(out); } };
    // Some never finish after a broken body.
    const timer = setTimeout(end, 100);
    let b;
    try { b = make({ headers: { 'content-type': kind } }); } catch { clearTimeout(timer); return done(null); }
    b.on('field', (name, value) => out.fields.push([name ?? '', String(value)]));
    b.on('file', (name, stream, info) => {
      out.files.push([name ?? '', (typeof info === 'object' ? info.filename : info) ?? '']);
      stream.on('error', () => {});
      stream.resume();
    });
    b.on('error', end); b.on('close', end); b.on('finish', () => setImmediate(end));
    b.end(body);
  });
}

function flat(v, name, out) {
  if (v !== null && typeof v === 'object') {
    for (const k of Object.keys(v)) { out.push(['key', k]); flat(v[k], k, out); }
  } else out.push([typeof v === 'string' ? 'text' : 'other', String(v)]);
}

async function see(format, kind, body) {
  if (format === 'multipart') {
    return {
      busboy: await busboy((c) => Busboy(c), kind, body),
      'fastify-busboy': await busboy((c) => new FastifyBusboy(c), kind, body),
    };
  }
  if (format === 'json') {
    // As Express and Fastify do: decode, drop the mark at the start, parse.
    try {
      const fields = [];
      flat(JSON.parse(new TextDecoder().decode(body)), '', fields);
      return { 'JSON.parse': { fields, files: [] } };
    } catch { return { 'JSON.parse': null }; }
  }
  if (format === 'form') {
    return {
      URLSearchParams: { fields: [...new URLSearchParams(body.toString('utf8'))], files: [] },
      querystring: { fields: Object.entries(require('querystring').parse(body.toString('utf8'), '&', '=', { maxKeys: 0 }))
        .flatMap(([k, v]) => [].concat(v).map((x) => [k, x])), files: [] },
      busboy: await busboy((c) => Busboy(c), kind, body),
    };
  }
  return {};
}

(async () => {
  const format = process.argv[2];
  let data = Buffer.alloc(0);
  for await (const chunk of process.stdin) {
    data = data.length ? Buffer.concat([data, chunk]) : chunk;
    let at = 0;
    for (;;) {
      if (data.length < at + 4) break;
      const n = data.readUInt32BE(at);
      if (data.length < at + 8 + n) break;
      const m = data.readUInt32BE(at + 4 + n);
      if (data.length < at + 8 + n + m) break;
      const kind = data.toString('latin1', at + 4, at + 4 + n);
      const seen = await see(format, kind, data.subarray(at + 8 + n, at + 8 + n + m));
      process.stdout.write(JSON.stringify(seen) + '\n');
      at += 8 + n + m;
    }
    data = data.subarray(at);
  }
})();
