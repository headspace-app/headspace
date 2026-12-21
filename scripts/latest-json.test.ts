import { describe, expect, it } from 'vitest';
// @ts-expect-error: a plain .mjs script without types
import { latestJson, platformKeys } from './latest-json.mjs';

describe('latest.json', () => {
  it('maps update files to the updater platform keys', () => {
    expect(platformKeys('Headspace_aarch64.app.tar.gz')).toEqual(['darwin-aarch64', 'darwin-aarch64-app']);
    expect(platformKeys('Headspace_x64.app.tar.gz')).toEqual(['darwin-x86_64', 'darwin-x86_64-app']);
    expect(platformKeys('Headspace_0.2.0_x64-setup.exe')).toEqual(['windows-x86_64', 'windows-x86_64-nsis']);
    expect(platformKeys('Headspace_0.2.0_x64_en-US.msi')).toEqual(['windows-x86_64-msi']);
    expect(platformKeys('Headspace_0.2.0_amd64.AppImage')).toEqual(['linux-x86_64', 'linux-x86_64-appimage']);
    expect(platformKeys('Headspace_0.2.0_amd64.deb')).toEqual(['linux-x86_64-deb']);
    expect(platformKeys('Headspace-0.2.0-1.x86_64.rpm')).toEqual(['linux-x86_64-rpm']);
    expect(platformKeys('Headspace_0.2.0_aarch64.dmg')).toEqual([]);
  });

  it('builds the manifest', () => {
    const json = latestJson({
      version: '0.2.0',
      notes: 'Notes',
      pubDate: '2027-01-10T12:00:00Z',
      baseUrl: 'https://github.com/o/r/releases/download/v0.2.0/',
      signatures: { 'Headspace_x64.app.tar.gz': 'SIG-MAC\n', 'Headspace_0.2.0_x64-setup.exe': 'SIG-WIN' },
    });
    expect(json).toEqual({
      version: '0.2.0',
      notes: 'Notes',
      pub_date: '2027-01-10T12:00:00Z',
      platforms: {
        'darwin-x86_64': { signature: 'SIG-MAC', url: 'https://github.com/o/r/releases/download/v0.2.0/Headspace_x64.app.tar.gz' },
        'darwin-x86_64-app': { signature: 'SIG-MAC', url: 'https://github.com/o/r/releases/download/v0.2.0/Headspace_x64.app.tar.gz' },
        'windows-x86_64': { signature: 'SIG-WIN', url: 'https://github.com/o/r/releases/download/v0.2.0/Headspace_0.2.0_x64-setup.exe' },
        'windows-x86_64-nsis': { signature: 'SIG-WIN', url: 'https://github.com/o/r/releases/download/v0.2.0/Headspace_0.2.0_x64-setup.exe' },
      },
    });
  });
});
