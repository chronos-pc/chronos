/*
 * Online account and sync for the interface: keeps the session, syncs regularly and after
 * each change, and tells the screens what changed. The protocol and the encryption are in
 * sync-core.ts, the database half in src-tauri/src/sync.rs, the server in server/server.mjs.
 */
import { exchange, openSession, request, ServerError, type Applied, type Session, type SyncRecord } from './sync-core';
import { isTauri } from './window';

/** Address of the official server, once it is online. */
export const DEFAULT_SERVER = '';
/**
 * Accounts are offered once the official server is online (DEFAULT_SERVER set). Until
 * then Réglages says they are coming; everything else works without them.
 */
export const ACCOUNTS_AVAILABLE = DEFAULT_SERVER !== '';
const STORE = 'sync';
const EVERY_MS = 2 * 60_000;
const AFTER_CHANGE_MS = 4_000;

/** What the interface shows. */
export const account = $state({
  signedIn: false,
  email: '',
  server: '',
  lastSync: null as number | null,
  syncing: false,
  error: '',
});

let session: Session | null = load();
publish();

function load(): Session | null {
  try {
    const raw = localStorage.getItem(STORE);
    return raw ? (JSON.parse(raw) as Session) : null;
  } catch {
    return null;
  }
}

function save() {
  try {
    if (session) localStorage.setItem(STORE, JSON.stringify(session));
    else localStorage.removeItem(STORE);
  } catch {
    /* storage unavailable: the session lasts until the app closes */
  }
  publish();
}

function publish() {
  account.signedIn = session !== null;
  account.email = session?.email ?? '';
  account.server = session?.server ?? '';
  account.lastSync = session?.lastSync ?? null;
}

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(command, args);
}

const database = {
  exportRecords: () => invoke<SyncRecord[]>('sync_export'),
  applyRecords: (records: SyncRecord[]) => invoke<Applied>('sync_apply', { records }),
};

/** Creates the account (`create`) or logs in. Rejects with a sentence for the user. */
export async function signIn(server: string, email: string, password: string, create: boolean): Promise<void> {
  if (!isTauri) throw "Disponible dans l'application installée";
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) throw 'Adresse e-mail invalide';
  if (create && password.length < 10) throw 'Choisis un mot de passe de 10 caractères au moins';
  try {
    session = await openSession(server, email, password, create);
  } catch (error) {
    throw error instanceof Error ? error.message : String(error);
  }
  account.error = '';
  save();
  await syncNow();
}

export async function signOut(): Promise<void> {
  if (!session) return;
  const { server, token } = session;
  session = null;
  save();
  account.error = '';
  await request(server, 'POST', '/v1/logout', {}, token).catch(() => {});
  await invoke('sync_forget').catch(() => {});
}

/** Deletes the account and its copy on the server (the data stays on the PCs). */
export async function deleteAccount(): Promise<void> {
  if (!session) return;
  try {
    await request(session.server, 'DELETE', '/v1/account', undefined, session.token);
  } catch (error) {
    throw error instanceof Error ? error.message : String(error);
  }
  await signOut();
}

let running: Promise<void> | null = null;

/** Receives the other PCs' changes, then sends this PC's. */
export function syncNow(): Promise<void> {
  running ??= run().finally(() => (running = null));
  return running;
}

async function run() {
  if (!session || !isTauri) return;
  account.syncing = true;
  try {
    const changes = await exchange(session, database);
    account.error = '';
    save();
    if (changes) window.dispatchEvent(new CustomEvent('chronos-synced', { detail: changes }));
  } catch (error) {
    if (error instanceof ServerError && error.status === 401) {
      session = null;
      save();
      account.error = 'Session expirée : reconnecte-toi pour reprendre la synchronisation';
    } else {
      account.error = error instanceof Error ? error.message : String(error);
    }
  } finally {
    account.syncing = false;
  }
}

let soon: ReturnType<typeof setTimeout> | undefined;

/** After a change here: sync in a few seconds (several changes, one sync). */
export function requestSync(): void {
  if (!session) return;
  clearTimeout(soon);
  soon = setTimeout(() => void syncNow(), AFTER_CHANGE_MS);
}

/** Called once by the main window: syncs now, then regularly. */
export function startSync(): () => void {
  void syncNow();
  const timer = setInterval(() => void syncNow(), EVERY_MS);
  return () => clearInterval(timer);
}

/** The account's PCs and their screen time. */
export interface Device {
  name: string;
  thisPc: boolean;
  todayMinutes: number;
  weekMinutes: number;
  lastSeen: number | null;
}

export function fetchDevices(): Promise<Device[]> {
  return isTauri ? invoke<Device[]>('sync_devices') : Promise.resolve([]);
}
