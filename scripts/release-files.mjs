#!/usr/bin/env node
// The "Files" section of a release's description: what each uploaded file is. Used by the
// Release workflow once all platforms are built; also runnable by hand:
//   scripts/release-files.mjs Headspace_0.2.0_aarch64.dmg latest.json …

/** Installers first (by platform), then update packages, signatures, latest.json, checksums. */
const KINDS = [
  [/_aarch64\.dmg$/, 'Installer for Apple Silicon Macs: download this one'],
  [/_(x64|x86_64)\.dmg$/, 'Installer for Intel Macs: download this one'],
  [/-setup\.exe$/, 'Installer for Windows (64-bit): download this one'],
  [/\.msi$/, 'Windows Installer package (64-bit), for managed installs'],
  [/\.deb$/, 'Package for Debian and Ubuntu (64-bit)'],
  [/\.rpm$/, 'Package for Fedora, RHEL and openSUSE (64-bit)'],
  [/\.AppImage$/, 'App for any Linux (64-bit): make it executable and run it'],
  [/aarch64.*\.app\.tar\.gz$/, 'Update package for Apple Silicon Macs (used by the app\'s updater)'],
  [/(x64|x86_64).*\.app\.tar\.gz$/, 'Update package for Intel Macs (used by the app\'s updater)'],
  [/\.app\.tar\.gz$/, 'Update package for macOS (used by the app\'s updater)'],
];

const what = (name) => KINDS.findIndex(([re]) => re.test(name));

const describeSig = (target) => {
  if (target.endsWith('-setup.exe')) return 'Signature of the Windows installer (used by the app\'s updater)';
  if (target.endsWith('.msi')) return 'Signature of the Windows Installer package (used by the app\'s updater)';
  if (target.endsWith('.AppImage')) return 'Signature of the Linux AppImage (used by the app\'s updater)';
  if (target.endsWith('.deb')) return 'Signature of the Debian package (used by the app\'s updater)';
  if (target.endsWith('.rpm')) return 'Signature of the RPM package (used by the app\'s updater)';
  return 'Signature (used by the app\'s updater)';
};

/** The section as Markdown, for the file names on a release. */
export function filesSection(names) {
  const set = new Set(names);
  const rows = [];
  // Update packages are listed with their signature on one row (`x.app.tar.gz` + `.sig`).
  const paired = new Set([...set].filter((n) => n.endsWith('.app.tar.gz') && set.has(`${n}.sig`)).map((n) => `${n}.sig`));
  const known = [...set]
    .filter((n) => what(n) >= 0)
    .sort((a, b) => what(a) - what(b) || a.localeCompare(b));
  for (const n of known) {
    const file = paired.has(`${n}.sig`) ? `\`${n}\` + \`.sig\`` : `\`${n}\``;
    rows.push([file, KINDS[what(n)][1]]);
  }
  const sigs = [...set].filter((n) => n.endsWith('.sig') && !paired.has(n)).sort();
  for (const n of sigs) rows.push([`\`${n}\``, describeSig(n.slice(0, -4))]);
  if (set.has('latest.json')) rows.push(['`latest.json`', 'Update information (used by the app\'s updater)']);
  const listed = new Set([...known, ...paired, ...sigs, 'latest.json', 'SHA256SUMS']);
  for (const n of [...set].filter((x) => !listed.has(x)).sort()) rows.push([`\`${n}\``, '']);
  if (set.has('SHA256SUMS')) {
    rows.push(['`SHA256SUMS`', 'Checksums to verify the downloads: `shasum -a 256 -c SHA256SUMS` (Linux: `sha256sum -c SHA256SUMS`)']);
  }
  return ['## Files', '', '| File | What it is |', '|---|---|', ...rows.map(([f, d]) => `| ${f} | ${d} |`)].join('\n');
}

if (import.meta.url === `file://${process.argv[1]}`) {
  console.log(filesSection(process.argv.slice(2).map((p) => p.split(/[\\/]/).pop())));
}
