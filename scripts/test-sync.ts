// End-to-end test of the online sync: a real server (server/server.mjs) on a free port,
// two "PCs" (two fresh databases, read and merged by the development build of the app),
// and the very protocol code of the interface (src/lib/sync-core.ts).
//
//   npm run tauri build -- --debug   (or any debug build of src-tauri)
//   node scripts/test-sync.ts
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { exchange, openSession, ServerError, type LocalStore, type SyncRecord } from '../src/lib/sync-core.ts';

const root = join(import.meta.dirname, '..');
const exe = join(root, 'src-tauri', 'target', 'debug', 'chronos.exe');
const work = mkdtempSync(join(tmpdir(), 'chronos-sync-'));
const port = 18_000 + Math.floor(Math.random() * 1000);
const server = `http://localhost:${port}`;
let failures = 0;

function check(ok: boolean, what: string) {
  console.log(`${ok ? '  ok ' : '  ÉCHEC'}  ${what}`);
  if (!ok) failures++;
}

function cli(...args: string[]): string {
  // A build without these options would open the whole app: never wait more than 30 s.
  const run = spawnSync(exe, args, { encoding: 'utf8', timeout: 30_000 });
  if (run.status !== 0 || run.stderr.trim()) throw new Error(`chronos ${args[0]} : ${run.stderr}`);
  return run.stdout;
}

/** A PC: its database, read and merged by the app's own code. */
function pc(name: string): LocalStore & { db: string; sql: DatabaseSync } {
  const db = join(work, `${name}.db`);
  cli('--sync-export', db); // creates the database with the current schema
  return {
    db,
    sql: new DatabaseSync(db),
    exportRecords: async () => JSON.parse(cli('--sync-export', db)) as SyncRecord[],
    applyRecords: async (records) => {
      const file = join(work, `${name}-in.json`);
      writeFileSync(file, JSON.stringify(records));
      return JSON.parse(cli('--sync-apply', db, file));
    },
  };
}

const serverProcess = spawn(process.execPath, [join(root, 'server', 'server.mjs')], {
  env: { ...process.env, PORT: String(port), DATA_DIR: work },
  stdio: ['ignore', 'ignore', 'inherit'],
});

try {
  // Wait for the server.
  for (let i = 0; i < 50; i++) {
    try {
      if ((await fetch(`${server}/v1/health`)).ok) break;
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }

  const a = pc('a');
  const b = pc('b');
  const email = 'test@exemple.fr';
  const password = 'un mot de passe solide';

  // PC A: a task, a quota on a website, a daily goal.
  const now = Math.floor(Date.now() / 1000);
  a.sql.exec(`INSERT INTO tasks (title, created) VALUES ('Monter la vidéo secrète', ${now})`);
  a.sql.exec(`INSERT INTO apps (path, kind, exe, name, category) VALUES ('site:tiktok.com', 'site', '', 'tiktok.com', 'social')`);
  a.sql.exec(`INSERT INTO block_rules (app_id, mode, days, quota_min) VALUES (1, 'quota', 127, 30)`);
  a.sql.exec(`INSERT INTO settings (key, value) VALUES ('daily_goal_min', '180')`);

  console.log('Compte et premier envoi');
  const sessionA = await openSession(server, email, password, true);
  await exchange(sessionA, a);
  check(Object.keys(sessionA.sent).length === 3, 'PC A a envoyé sa tâche, son blocage et son objectif');

  let refused = false;
  try {
    await openSession(server, email, 'mauvais mot de passe', false);
  } catch (error) {
    refused = error instanceof ServerError && error.status === 401;
  }
  check(refused, 'un mauvais mot de passe est refusé');

  console.log('Deuxième PC');
  const sessionB = await openSession(server, email, password, false);
  const received = await exchange(sessionB, b);
  check(received?.tasks === 1 && received.rules === 1 && received.goal, 'PC B reçoit tâche, blocage et objectif');
  const taskB = b.sql.prepare('SELECT id, title FROM tasks').get() as { id: number; title: string };
  check(taskB?.title === 'Monter la vidéo secrète', 'la tâche a le bon titre sur PC B');
  check((b.sql.prepare("SELECT value FROM settings WHERE key = 'daily_goal_min'").get() as { value: string }).value === '180', "l'objectif est de 3 h sur PC B");
  check((b.sql.prepare('SELECT quota_min FROM block_rules').get() as { quota_min: number }).quota_min === 30, 'le quota de 30 min est sur PC B');
  const echo = await exchange(sessionB, b);
  check(echo === null, 'rien ne revient en double');

  console.log('Modifications croisées');
  await new Promise((resolve) => setTimeout(resolve, 20));
  b.sql.exec(`UPDATE tasks SET title = 'Monter la vidéo (v2)' WHERE id = ${taskB.id}`);
  await exchange(sessionB, b);
  await exchange(sessionA, a);
  check((a.sql.prepare('SELECT title FROM tasks').get() as { title: string }).title === 'Monter la vidéo (v2)', 'le nouveau titre arrive sur PC A');

  await new Promise((resolve) => setTimeout(resolve, 20));
  a.sql.exec('DELETE FROM tasks');
  a.sql.exec('DELETE FROM block_rules');
  await exchange(sessionA, a);
  await exchange(sessionB, b);
  check((b.sql.prepare('SELECT COUNT(*) AS n FROM tasks').get() as { n: number }).n === 0, 'la tâche supprimée sur PC A disparaît de PC B');
  check((b.sql.prepare('SELECT COUNT(*) AS n FROM block_rules').get() as { n: number }).n === 0, 'le blocage supprimé disparaît aussi');

  console.log('Ce que voit le serveur');
  const stored = new DatabaseSync(join(work, 'chronos-sync.db'), { readOnly: true });
  const dump = JSON.stringify([
    stored.prepare('SELECT * FROM accounts').all(),
    stored.prepare('SELECT * FROM records').all(),
  ], (_key, value) => (value instanceof Uint8Array ? Buffer.from(value).toString('hex') : value));
  check(!/vidéo|tiktok|exemple\.fr|quota|180/i.test(dump), 'aucun titre, site, e-mail ni réglage lisible sur le serveur');
  stored.close();
  a.sql.close();
  b.sql.close();
} catch (error) {
  console.error(error);
  failures++;
} finally {
  serverProcess.kill();
  await new Promise((resolve) => setTimeout(resolve, 200));
  try {
    rmSync(work, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  } catch {
    /* a file still open: the system cleans its temporary folder */
  }
}

console.log(failures ? `\n${failures} échec(s)` : '\nSynchronisation : tout est bon');
process.exit(failures ? 1 : 0);
