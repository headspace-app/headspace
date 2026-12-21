import { describe, expect, it } from 'vitest';
// @ts-expect-error: a plain .mjs script without types
import { releaseNotes } from './release-notes.mjs';

const log = `# Changelog

## [Unreleased]

- Next thing

## [0.2.0] - 2027-01-10

### Added

- Quick Launch

## [0.1.0] - 2026-12-01

- First
`;

describe('releaseNotes', () => {
  it('takes one version section', () => {
    expect(releaseNotes(log, '0.2.0')).toBe('### Added\n\n- Quick Launch');
    expect(releaseNotes(log, '0.1.0')).toBe('- First');
    expect(releaseNotes(log, '0.3.0')).toBeNull();
  });
});
