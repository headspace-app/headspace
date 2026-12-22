import { describe, expect, it } from 'vitest';
// @ts-expect-error: a plain .mjs script without types
import { filesSection, installSection } from './release-files.mjs';

describe('filesSection', () => {
  it('describes every file, installers first', () => {
    const names = [
      'latest.json',
      'Headspace_0.2.0_amd64.AppImage.sig',
      'Headspace_x64.app.tar.gz',
      'Headspace_x64.app.tar.gz.sig',
      'Headspace_0.2.0_x64-setup.exe.sig',
      'Headspace_0.2.0_x64-setup.exe',
      'Headspace_0.2.0_x64_en-US.msi',
      'Headspace_0.2.0_amd64.deb',
      'Headspace-0.2.0-1.x86_64.rpm',
      'Headspace_0.2.0_amd64.AppImage',
      'Headspace_aarch64.app.tar.gz',
      'Headspace_aarch64.app.tar.gz.sig',
      'Headspace_0.2.0_x64.dmg',
      'Headspace_0.2.0_aarch64.dmg',
      'SHA256SUMS',
    ];
    const lines = filesSection(names).split('\n');
    expect(lines.slice(0, 4)).toEqual(['## Files', '', '| File | What it is |', '|---|---|']);
    const files = lines.slice(4).map((l: string) => l.split(' | ')[0].slice(2));
    expect(files).toEqual([
      '`Headspace_0.2.0_aarch64.dmg`',
      '`Headspace_0.2.0_x64.dmg`',
      '`Headspace_0.2.0_x64-setup.exe`',
      '`Headspace_0.2.0_x64_en-US.msi`',
      '`Headspace_0.2.0_amd64.deb`',
      '`Headspace-0.2.0-1.x86_64.rpm`',
      '`Headspace_0.2.0_amd64.AppImage`',
      '`Headspace_aarch64.app.tar.gz` + `.sig`',
      '`Headspace_x64.app.tar.gz` + `.sig`',
      '`Headspace_0.2.0_amd64.AppImage.sig`',
      '`Headspace_0.2.0_x64-setup.exe.sig`',
      '`latest.json`',
      '`SHA256SUMS`',
    ]);
    expect(lines[4]).toContain('Apple Silicon Macs: download this one');
    expect(lines.at(-1)).toContain('shasum -a 256 -c SHA256SUMS');
  });

  it('lists unknown files too', () => {
    expect(filesSection(['notes.txt'])).toContain('| `notes.txt` |  |');
  });
});

describe('installSection', () => {
  const names = ['Headspace_0.2.0_aarch64.dmg', 'Headspace_0.2.0_x64-setup.exe', 'Headspace_0.2.0_amd64.deb'];
  it('explains opening builds that are not notarized or signed', () => {
    const all = installSection(names);
    expect(all).toMatch(/^## Installing/);
    expect(all).toContain('Open Anyway');
    expect(all).toContain('Run anyway');
    expect(installSection(names, { macNotarized: true })).not.toContain('macOS');
    expect(installSection(names, { macNotarized: true, windowsSigned: true })).toBe('');
    expect(installSection(['Headspace_0.2.0_amd64.deb'])).toBe('');
  });
});
