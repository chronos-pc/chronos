// Chronos sync server: keeps each account's records, encrypted by the app before they
// leave the PC. The server never sees a password, an email address (only its SHA-256),
// nor any content: just opaque records, each with an opaque id.
//
// Node.js 22.5 or later, no dependencies:  node server/server.mjs
// Environment:
//   PORT             default 8787
//   DATA_DIR         where chronos-sync.db is kept (default: ./data)
//   ALLOWED_ORIGINS  comma-separated origins allowed to call it (default: the app's)
import { createServer } from 'node:http';
import { createHash, randomBytes, scryptSync, timingSafeEqual } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const PORT = Number(process.env.PORT ?? 8787);
const DATA_DIR = process.env.DATA_DIR ?? join(process.cwd(), 'data');
const ORIGINS = (process.env.ALLOWED_ORIGINS ?? 'http://tauri.localhost,tauri://localhost,http://localhost:1420')
  .split(',')
  .map((origin) => origin.trim())
  .filter(Boolean);
const MAX_BODY = 2 * 1024 * 1024;
const MAX_RECORD = 64 * 1024;
const MAX_RECORDS = 20_000;
const PAGE = 500;
/** Sign-up and log-in attempts per address and per hour. */
const ATTEMPTS_PER_HOUR = 20;

mkdirSync(DATA_DIR, { recursive: true });
const db = new DatabaseSync(join(DATA_DIR, 'chronos-sync.db'));
db.exec(`
  PRAGMA journal_mode = WAL;
  CREATE TABLE IF NOT EXISTS accounts (
    id        INTEGER PRIMARY KEY,
    email_sha TEXT NOT NULL UNIQUE,
    auth_salt BLOB NOT NULL,
    auth_hash BLOB NOT NULL,
    seq       INTEGER NOT NULL DEFAULT 0,
    created   INTEGER NOT NULL
  );
  CREATE TABLE IF NOT EXISTS tokens (
    token_sha TEXT PRIMARY KEY,
    account   INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    created   INTEGER NOT NULL,
    used      INTEGER NOT NULL
  );
  CREATE TABLE IF NOT EXISTS records (
    account INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    id      TEXT NOT NULL,
    seq     INTEGER NOT NULL,
    data    TEXT NOT NULL,
    PRIMARY KEY (account, id)
  );
  CREATE INDEX IF NOT EXISTS records_by_seq ON records (account, seq);
`);
db.exec('PRAGMA foreign_keys = ON');

const sha256 = (text) => createHash('sha256').update(text).digest('hex');
const now = () => Math.floor(Date.now() / 1000);

class Failure extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

const attempts = new Map();
function limit(key) {
  const hour = Math.floor(Date.now() / 3_600_000);
  const entry = attempts.get(key);
  const count = entry && entry.hour === hour ? entry.count + 1 : 1;
  attempts.set(key, { hour, count });
  if (count > ATTEMPTS_PER_HOUR) throw new Failure(429, 'Trop de tentatives, réessaie dans une heure');
}

/** The client sends its email's SHA-256 and a key derived from the password (64 hex). */
function credentials(body) {
  const email = String(body.emailSha ?? '');
  const key = String(body.authKey ?? '');
  if (!/^[0-9a-f]{64}$/.test(email) || !/^[0-9a-f]{64}$/.test(key)) {
    throw new Failure(400, 'Identifiants invalides');
  }
  return { email, key: Buffer.from(key, 'hex') };
}

function issueToken(account) {
  const token = randomBytes(32).toString('hex');
  db.prepare('INSERT INTO tokens (token_sha, account, created, used) VALUES (?, ?, ?, ?)').run(
    sha256(token),
    account,
    now(),
    now(),
  );
  return token;
}

function accountOf(request) {
  const header = request.headers.authorization ?? '';
  const token = header.startsWith('Bearer ') ? header.slice(7) : '';
  const row = token ? db.prepare('SELECT account FROM tokens WHERE token_sha = ?').get(sha256(token)) : undefined;
  if (!row) throw new Failure(401, 'Session expirée, reconnecte-toi');
  db.prepare('UPDATE tokens SET used = ? WHERE token_sha = ?').run(now(), sha256(token));
  return row.account;
}

const routes = {
  'GET /v1/health': () => ({ ok: true }),

  'POST /v1/signup': (_request, body) => {
    const { email, key } = credentials(body);
    limit(`signup:${email}`);
    if (db.prepare('SELECT 1 FROM accounts WHERE email_sha = ?').get(email)) {
      throw new Failure(409, 'Un compte existe déjà avec cette adresse');
    }
    const salt = randomBytes(16);
    const { lastInsertRowid } = db
      .prepare('INSERT INTO accounts (email_sha, auth_salt, auth_hash, created) VALUES (?, ?, ?, ?)')
      .run(email, salt, scryptSync(key, salt, 32), now());
    return { token: issueToken(Number(lastInsertRowid)) };
  },

  'POST /v1/login': (_request, body) => {
    const { email, key } = credentials(body);
    limit(`login:${email}`);
    const account = db.prepare('SELECT id, auth_salt, auth_hash FROM accounts WHERE email_sha = ?').get(email);
    const expected = account ? Buffer.from(account.auth_hash) : randomBytes(32);
    const given = scryptSync(key, account ? Buffer.from(account.auth_salt) : randomBytes(16), 32);
    if (!account || !timingSafeEqual(expected, given)) throw new Failure(401, 'Adresse ou mot de passe incorrect');
    return { token: issueToken(account.id) };
  },

  'POST /v1/logout': (request) => {
    const token = (request.headers.authorization ?? '').slice(7);
    db.prepare('DELETE FROM tokens WHERE token_sha = ?').run(sha256(token));
    return { ok: true };
  },

  'GET /v1/records': (request, _body, url) => {
    const account = accountOf(request);
    const since = Math.max(0, Number(url.searchParams.get('since') ?? 0) || 0);
    const records = db
      .prepare('SELECT id, seq, data FROM records WHERE account = ? AND seq > ? ORDER BY seq LIMIT ?')
      .all(account, since, PAGE);
    const { seq } = db.prepare('SELECT seq FROM accounts WHERE id = ?').get(account);
    return { records, seq: records.length === PAGE ? records[records.length - 1].seq : seq, more: records.length === PAGE };
  },

  'POST /v1/records': (request, body) => {
    const account = accountOf(request);
    const records = Array.isArray(body.records) ? body.records : [];
    for (const record of records) {
      if (!/^[0-9a-f]{32}$/.test(String(record.id)) || typeof record.data !== 'string' || record.data.length > MAX_RECORD) {
        throw new Failure(400, 'Enregistrement invalide');
      }
    }
    const { count } = db.prepare('SELECT COUNT(*) AS count FROM records WHERE account = ?').get(account);
    if (count + records.length > MAX_RECORDS) throw new Failure(413, 'Trop de données pour ce compte');
    db.exec('BEGIN IMMEDIATE');
    try {
      let { seq } = db.prepare('SELECT seq FROM accounts WHERE id = ?').get(account);
      const put = db.prepare(
        'INSERT INTO records (account, id, seq, data) VALUES (?, ?, ?, ?) ON CONFLICT (account, id) DO UPDATE SET seq = excluded.seq, data = excluded.data',
      );
      for (const record of records) put.run(account, record.id, ++seq, record.data);
      db.prepare('UPDATE accounts SET seq = ? WHERE id = ?').run(seq, account);
      db.exec('COMMIT');
      return { seq };
    } catch (error) {
      db.exec('ROLLBACK');
      throw error;
    }
  },

  'DELETE /v1/account': (request) => {
    const account = accountOf(request);
    db.prepare('DELETE FROM accounts WHERE id = ?').run(account);
    return { ok: true };
  },
};

function readBody(request) {
  return new Promise((resolve, reject) => {
    let size = 0;
    const chunks = [];
    request.on('data', (chunk) => {
      size += chunk.length;
      if (size > MAX_BODY) {
        reject(new Failure(413, 'Requête trop grosse'));
        request.destroy();
      } else chunks.push(chunk);
    });
    request.on('end', () => {
      if (!chunks.length) return resolve({});
      try {
        resolve(JSON.parse(Buffer.concat(chunks).toString('utf8')));
      } catch {
        reject(new Failure(400, 'JSON invalide'));
      }
    });
    request.on('error', reject);
  });
}

const server = createServer(async (request, response) => {
  const origin = request.headers.origin;
  const headers = { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' };
  if (origin && ORIGINS.includes(origin)) {
    Object.assign(headers, {
      'Access-Control-Allow-Origin': origin,
      'Access-Control-Allow-Headers': 'Authorization, Content-Type',
      'Access-Control-Allow-Methods': 'GET, POST, DELETE',
      'Access-Control-Max-Age': '600',
      Vary: 'Origin',
    });
  }
  if (request.method === 'OPTIONS') {
    response.writeHead(204, headers).end();
    return;
  }
  const url = new URL(request.url ?? '/', 'http://server');
  const route = routes[`${request.method} ${url.pathname}`];
  try {
    if (!route) throw new Failure(404, 'Introuvable');
    const body = request.method === 'POST' ? await readBody(request) : {};
    const answer = JSON.stringify(route(request, body, url));
    response.writeHead(200, headers).end(answer);
  } catch (error) {
    const status = error instanceof Failure ? error.status : 500;
    if (status === 500) console.error(error);
    response.writeHead(status, headers).end(JSON.stringify({ error: status === 500 ? 'Erreur du serveur' : error.message }));
  }
});

server.listen(PORT, () => console.log(`Chronos sync: http://localhost:${PORT} (données : ${DATA_DIR})`));
