#!/usr/bin/env node
// The release notes for a version, from CHANGELOG.md: scripts/release-notes.mjs 0.2.0
// Prints the body of the "## [0.2.0]" section (used by the Release workflow).
import { readFileSync } from 'node:fs';

export function releaseNotes(changelog, version) {
  const lines = changelog.split('\n');
  const start = lines.findIndex((l) => l.startsWith(`## [${version}]`));
  if (start < 0) return null;
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((l) => /^## \[/.test(l));
  return (end < 0 ? rest : rest.slice(0, end))
    .join('\n')
    .replace(/^\n?\[[^\]]+\]: .*$/gm, '')
    .trim();
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const version = (process.argv[2] ?? '').replace(/^v/, '');
  const notes = releaseNotes(readFileSync('CHANGELOG.md', 'utf8'), version);
  if (notes === null) {
    console.error(`CHANGELOG.md has no "## [${version}]" section. Rename "## [Unreleased]" to it before tagging.`);
    process.exit(1);
  }
  console.log(notes || `Headspace ${version}`);
}
