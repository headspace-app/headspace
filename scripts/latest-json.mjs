#!/usr/bin/env node
// latest.json, what installed copies read to find updates, from a release's files:
//   scripts/latest-json.mjs <folder> <version> <download-url-base> [notes.md] > latest.json
// Each update file has a `.sig` next to it (made by the build with the update key). The
// updater looks for "<os>-<arch>-<installer>" first, then "<os>-<arch>".
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const arch = (name) => (/aarch64|arm64/.test(name) ? 'aarch64' : /x64|amd64|x86_64/.test(name) ? 'x86_64' : null);

/** The platform keys a file is the update for (the first is preferred for `<os>-<arch>`). */
export function platformKeys(name) {
  const a = arch(name);
  if (!a) return [];
  if (name.endsWith('.app.tar.gz')) return [`darwin-${a}`, `darwin-${a}-app`];
  if (name.endsWith('-setup.exe')) return [`windows-${a}`, `windows-${a}-nsis`];
  if (name.endsWith('.msi')) return [`windows-${a}-msi`];
  if (name.endsWith('.AppImage')) return [`linux-${a}`, `linux-${a}-appimage`];
  if (name.endsWith('.deb')) return [`linux-${a}-deb`];
  if (name.endsWith('.rpm')) return [`linux-${a}-rpm`];
  return [];
}

/**
 * @param {{ version: string, notes: string, pubDate: string, baseUrl: string,
 *           signatures: Record<string, string> }} release  signatures: file name → .sig text
 */
export function latestJson({ version, notes, pubDate, baseUrl, signatures }) {
  const platforms = {};
  for (const [name, signature] of Object.entries(signatures).sort(([x], [y]) => x.localeCompare(y))) {
    for (const key of platformKeys(name)) {
      platforms[key] ??= { signature: signature.trim(), url: `${baseUrl.replace(/\/$/, '')}/${encodeURIComponent(name)}` };
    }
  }
  return { version, notes, pub_date: pubDate, platforms };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [dir, version, baseUrl, notesFile] = process.argv.slice(2);
  if (!dir || !version || !baseUrl) {
    console.error('usage: scripts/latest-json.mjs <folder> <version> <download-url-base> [notes.md]');
    process.exit(1);
  }
  const signatures = {};
  for (const f of readdirSync(dir)) {
    if (f.endsWith('.sig') && platformKeys(f.slice(0, -4)).length) signatures[f.slice(0, -4)] = readFileSync(join(dir, f), 'utf8');
  }
  if (!Object.keys(signatures).length) {
    console.error(`No signed update files in ${dir}.`);
    process.exit(1);
  }
  const notes = notesFile ? readFileSync(notesFile, 'utf8').trim() : '';
  const json = latestJson({ version: version.replace(/^v/, ''), notes, pubDate: new Date().toISOString().replace(/\.\d+Z$/, 'Z'), baseUrl, signatures });
  console.log(JSON.stringify(json, null, 2));
}
