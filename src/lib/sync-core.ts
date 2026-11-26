/*
 * Online sync protocol: keys, encryption, and one exchange with the server. No Svelte and
 * no Tauri here, so `scripts/test-sync.ts` runs this very code against a real server.
 *
 * End-to-end encryption: the password never leaves the PC. From it and the email address
 * (PBKDF2-SHA-256, 600 000 rounds, then HKDF) come three keys:
 *   - "auth", sent to the server to log in (the server keeps only a scrypt hash of it);
 *   - "enc", which encrypts every record (AES-256-GCM) before it is sent;
 *   - "id", which turns a record's name into an opaque id (HMAC-SHA-256).
 * The server only learns the SHA-256 of the email address. A forgotten password cannot be
 * reset: the data stays on the PCs, but the account's copy can no longer be read.
 */

export interface SyncRecord {
  kind: string;
  key: string;
  /** Unix milliseconds of the change. */
  updated: number;
  deleted: boolean;
  value: unknown;
}

export interface Applied {
  tasks: number;
  rules: number;
  goal: boolean;
  /** "kind:key" of records older than the local version. */
  older: string[];
}

/** What a logged-in PC keeps. */
export interface Session {
  server: string;
  email: string;
  token: string;
  encKey: string;
  idKey: string;
  /** Last change received from the server. */
  seq: number;
  /** Version of each record the server holds ("kind:key" → updated). */
  sent: Record<string, number>;
  lastSync: number | null;
}

/** The database half (src-tauri/src/sync.rs). */
export interface LocalStore {
  exportRecords(): Promise<SyncRecord[]>;
  applyRecords(records: SyncRecord[]): Promise<Applied>;
}

const KDF_ROUNDS = 600_000;
const BATCH = 200;
const text = new TextEncoder();

export class ServerError extends Error {
  status: number;
  constructor(message: string, status: number) {
    super(message);
    this.status = status;
  }
}

const hex = (bytes: ArrayBuffer) => [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, '0')).join('');
function toBase64(bytes: ArrayBuffer | Uint8Array): string {
  let binary = '';
  for (const byte of new Uint8Array(bytes)) binary += String.fromCharCode(byte);
  return btoa(binary);
}
const fromBase64 = (value: string) => Uint8Array.from(atob(value), (c) => c.charCodeAt(0));

export function cleanEmail(email: string): string {
  return email.trim().toLowerCase();
}

export function cleanServer(server: string): string {
  const value = server.trim().replace(/\/+$/, '');
  if (!/^https?:\/\/[^\s/]+/i.test(value)) {
    throw new ServerError('Adresse du serveur invalide (exemple : https://sync.exemple.fr)', 0);
  }
  return value;
}

export async function deriveKeys(email: string, password: string) {
  const salt = text.encode(`chronos-sync:v1:${cleanEmail(email)}`);
  const base = await crypto.subtle.importKey('raw', text.encode(password.normalize('NFC')), 'PBKDF2', false, ['deriveBits']);
  const master = await crypto.subtle.deriveBits({ name: 'PBKDF2', hash: 'SHA-256', salt, iterations: KDF_ROUNDS }, base, 256);
  const hkdf = await crypto.subtle.importKey('raw', master, 'HKDF', false, ['deriveBits']);
  const part = (info: string) =>
    crypto.subtle.deriveBits({ name: 'HKDF', hash: 'SHA-256', salt: new Uint8Array(0), info: text.encode(info) }, hkdf, 256);
  return {
    authKey: hex(await part('auth')),
    encKey: toBase64(await part('enc')),
    idKey: toBase64(await part('id')),
    emailSha: hex(await crypto.subtle.digest('SHA-256', text.encode(cleanEmail(email)))),
  };
}

export async function request<T>(server: string, method: string, path: string, body?: unknown, token?: string): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`${server}${path}`, {
      method,
      headers: {
        ...(body ? { 'Content-Type': 'application/json' } : {}),
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
      },
      body: body ? JSON.stringify(body) : undefined,
    });
  } catch {
    throw new ServerError('Serveur injoignable : vérifie ta connexion Internet', 0);
  }
  const answer = (await response.json().catch(() => ({}))) as { error?: string };
  if (!response.ok) throw new ServerError(answer.error ?? `Erreur ${response.status}`, response.status);
  return answer as T;
}

/** Creates the account or logs in; returns a fresh session (nothing synced yet). */
export async function openSession(server: string, email: string, password: string, create: boolean): Promise<Session> {
  const address = cleanServer(server);
  const keys = await deriveKeys(email, password);
  const { token } = await request<{ token: string }>(address, 'POST', create ? '/v1/signup' : '/v1/login', {
    emailSha: keys.emailSha,
    authKey: keys.authKey,
  });
  return { server: address, email: email.trim(), token, encKey: keys.encKey, idKey: keys.idKey, seq: 0, sent: {}, lastSync: null };
}

async function recordId(session: Session, name: string): Promise<string> {
  const key = await crypto.subtle.importKey('raw', fromBase64(session.idKey), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  return hex(await crypto.subtle.sign('HMAC', key, text.encode(name))).slice(0, 32);
}

async function seal(record: SyncRecord, key: CryptoKey): Promise<string> {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const sealed = await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, key, text.encode(JSON.stringify(record)));
  const out = new Uint8Array(12 + sealed.byteLength);
  out.set(iv);
  out.set(new Uint8Array(sealed), 12);
  return toBase64(out);
}

async function unseal(data: string, key: CryptoKey): Promise<SyncRecord> {
  const bytes = fromBase64(data);
  const plain = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: bytes.slice(0, 12) }, key, bytes.slice(12));
  return JSON.parse(new TextDecoder().decode(plain)) as SyncRecord;
}

/**
 * Receives the other PCs' changes, then sends this PC's. Updates `session` in place;
 * returns what changed locally (null if nothing did).
 */
export async function exchange(session: Session, store: LocalStore): Promise<Applied | null> {
  const key = await crypto.subtle.importKey('raw', fromBase64(session.encKey), 'AES-GCM', false, ['encrypt', 'decrypt']);
  const changes: Applied = { tasks: 0, rules: 0, goal: false, older: [] };

  // 1. Receive.
  let more = true;
  while (more) {
    const page = await request<{ records: { data: string }[]; seq: number; more: boolean }>(
      session.server,
      'GET',
      `/v1/records?since=${session.seq}`,
      undefined,
      session.token,
    );
    const records: SyncRecord[] = [];
    for (const item of page.records) {
      try {
        records.push(await unseal(item.data, key));
      } catch {
        /* unreadable (made with another key): ignore it */
      }
    }
    if (records.length) {
      const applied = await store.applyRecords(records);
      for (const record of records) session.sent[`${record.kind}:${record.key}`] = record.updated;
      // Ours is newer: the server must get it again.
      for (const name of applied.older) session.sent[name] = -1;
      changes.tasks += applied.tasks;
      changes.rules += applied.rules;
      changes.goal ||= applied.goal;
    }
    session.seq = page.seq;
    more = page.more;
  }

  // 2. Send what changed here.
  const local = await store.exportRecords();
  const changed = local.filter((record) => (session.sent[`${record.kind}:${record.key}`] ?? -1) < record.updated);
  for (let i = 0; i < changed.length; i += BATCH) {
    const batch = changed.slice(i, i + BATCH);
    const records = await Promise.all(
      batch.map(async (record) => ({ id: await recordId(session, `${record.kind}:${record.key}`), data: await seal(record, key) })),
    );
    await request(session.server, 'POST', '/v1/records', { records }, session.token);
    for (const record of batch) session.sent[`${record.kind}:${record.key}`] = record.updated;
  }
  session.lastSync = Date.now();
  return changes.tasks || changes.rules || changes.goal ? changes : null;
}
