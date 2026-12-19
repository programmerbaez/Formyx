/**
 * Optional authenticated Streamable HTTP adapter, no npm dependencies.
 * Run on the user's machine; no tokens or certificates are installed by Formyx.
 */
import { createServer } from 'node:https';
import { readFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { randomBytes, timingSafeEqual } from 'node:crypto';
import { createInterface } from 'node:readline';
import { isAbsolute } from 'node:path';

const MAX = 131072;
const TTL = 10 * 60 * 1000;
const LIMIT = 8;
const env = process.env;
const token = env.FORMYX_MCP_TOKEN;
if (!token || Buffer.byteLength(token) < 32) throw new Error('FORMYX_MCP_TOKEN must contain at least 32 random characters.');
const config = JSON.parse(readFileSync(env.FORMYX_MCP_CONFIG ?? '', 'utf8'));
if (typeof config.command !== 'string' || !isAbsolute(config.command) || !Array.isArray(config.args) ||
    config.args.length !== 5 || config.args[0] !== '--mcp-remote' || config.args[1] !== '--database' ||
    typeof config.args[2] !== 'string' || !isAbsolute(config.args[2]) || config.args[3] !== '--project' ||
    typeof config.args[4] !== 'string' || !config.args[4]) throw new Error('Use the remote configuration exported from Formyx.');
const sessions = new Map();
const origins = new Set((env.FORMYX_MCP_ORIGINS || '').split(',').map((s) => s.trim()).filter(Boolean));
const protocols = new Set(['2024-11-05', '2025-03-26', '2025-06-18', '2025-11-25']);
const secret = Buffer.from(`Bearer ${token}`);
delete env.FORMYX_MCP_TOKEN; // never forward it to the child
function authorized(req) {
  const candidate = Buffer.from(req.headers.authorization || '');
  return candidate.length === secret.length && timingSafeEqual(candidate, secret);
}
function finish(res, status, body, headers = {}) {
  res.writeHead(status, { 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', ...(body ? { 'Content-Type': 'application/json' } : {}), ...headers });
  res.end(body ? JSON.stringify(body) : undefined);
}
function destroy(id) {
  const s = sessions.get(id);
  if (!s) return;
  sessions.delete(id);
  s.child.kill();
  if (s.pending) s.pending.reject(new Error('Session closed'));
}
function createSession() {
  if (sessions.size >= LIMIT) throw new Error('Session limit');
  const id = randomBytes(32).toString('hex');
  const child = spawn(config.command, config.args, { stdio: ['pipe', 'pipe', 'pipe'], shell: false, windowsHide: true });
  const s = { child, last: Date.now(), pending: null };
  sessions.set(id, s);
  child.stderr.resume(); // do not log project data
  child.stdin.on('error', () => destroy(id));
  child.on('error', () => destroy(id));
  child.on('exit', () => destroy(id));
  const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
  lines.on('line', (line) => {
    if (!s.pending) return;
    try {
      if (Buffer.byteLength(line) > 8 * 1024 * 1024) throw new Error('Response too large');
      const response = JSON.parse(line);
      if (response.id !== s.pending.id) throw new Error('Response id mismatch');
      s.pending.resolve(response);
    } catch (e) { s.pending.reject(e); destroy(id); }
  });
  return [id, s];
}
async function forward(id, s, msg) {
  if (s.pending) throw new Error('Session busy');
  s.last = Date.now();
  if (!Object.hasOwn(msg, 'id')) {
    s.child.stdin.write(JSON.stringify(msg) + '\n');
    return null;
  }
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { destroy(id); }, 30000);
    const done = (fn) => (value) => { clearTimeout(timer); s.pending = null; fn(value); };
    s.pending = { id: msg.id, resolve: done(resolve), reject: done(reject) };
    s.child.stdin.write(JSON.stringify(msg) + '\n', (e) => { if (e) destroy(id); });
  });
}
const server = createServer({
  cert: readFileSync(env.FORMYX_MCP_CERT ?? ''),
  key: readFileSync(env.FORMYX_MCP_KEY ?? ''),
  minVersion: 'TLSv1.2',
  requestTimeout: 15000,
  headersTimeout: 10000,
}, async (req, res) => {
  if (req.url !== '/mcp') return finish(res, 404);
  if (req.headers.origin && !origins.has(req.headers.origin)) return finish(res, 403);
  if (!authorized(req)) return finish(res, 401, { error: 'Authentication required' }, { 'WWW-Authenticate': 'Bearer' });
  const version = req.headers['mcp-protocol-version'];
  if (version && !protocols.has(version)) return finish(res, 400, { error: 'Unsupported MCP protocol version' });
  let id = req.headers['mcp-session-id'];
  let s = typeof id === 'string' ? sessions.get(id) : undefined;
  if (id && !s) return finish(res, 404);
  if (req.method === 'DELETE') {
    if (!s) return finish(res, 400);
    destroy(id);
    return finish(res, 204);
  }
  if (req.method !== 'POST') return finish(res, 405, undefined, { Allow: 'POST, DELETE' });
  if (!/^application\/json(?:\s*;|$)/i.test(req.headers['content-type'] || '')) return finish(res, 415);
  let msg;
  try {
    const chunks = [];
    let bytes = 0;
    for await (const chunk of req) {
      bytes += chunk.length;
      if (bytes > MAX) { finish(res, 413); return; }
      chunks.push(chunk);
    }
    msg = JSON.parse(Buffer.concat(chunks).toString('utf8'));
  } catch { return finish(res, 400); }
  if (!msg || typeof msg !== 'object' || Array.isArray(msg) || msg.jsonrpc !== '2.0' || typeof msg.method !== 'string' ||
    (Object.hasOwn(msg, 'id') && typeof msg.id !== 'number' && typeof msg.id !== 'string')) return finish(res, 400);
  let fresh = false;
  if (!s) {
    if (msg.method !== 'initialize' || !Object.hasOwn(msg, 'id')) return finish(res, 400, { error: 'Initialize a session first' });
    if (sessions.size >= LIMIT) return finish(res, 503);
    [id, s] = createSession();
    fresh = true;
  } else if (msg.method === 'initialize') return finish(res, 400);
  if (s.pending) return finish(res, 409);
  try {
    const response = await forward(id, s, msg);
    if (response === null) return finish(res, 202);
    if (fresh && response.error) { destroy(id); return finish(res, 200, response); }
    return finish(res, 200, response, fresh ? { 'Mcp-Session-Id': id } : {});
  } catch { destroy(id); return finish(res, 502, { error: 'Formyx session unavailable; check project permission' }); }
});
const sweep = setInterval(() => { for (const [id, s] of sessions) if (Date.now() - s.last > TTL) destroy(id); }, 30000);
sweep.unref();
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => {
  for (const id of sessions.keys()) destroy(id);
  server.close(() => process.exit(0));
});
const port = Number(env.FORMYX_MCP_PORT || '8443');
if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error('Invalid port');
server.listen(port, env.FORMYX_MCP_HOST || '127.0.0.1', () => console.error('Formyx MCP HTTPS adapter ready.'));
