import { describe, expect, it } from 'vitest';
import { baseName, dirName, fileSize, initials, longDate, relativeTime, shortSha, tildePath } from './format';

describe('format', () => {
  it('relative times', () => {
    const now = 1_700_000_000;
    expect(relativeTime(now - 10, now)).toBe('just now');
    expect(relativeTime(now - 12 * 60, now)).toBe('12m ago');
    expect(relativeTime(now - 3 * 3600, now)).toBe('3h ago');
    expect(relativeTime(now - 2 * 86400, now)).toBe('2d ago');
    expect(relativeTime(now - 15 * 86400, now)).toBe('2w ago');
    expect(relativeTime(now - 400 * 86400, now)).toMatch(/^[A-Z][a-z]{2} \d{1,2}, \d{4}$/);
    expect(relativeTime(now - 60 * 86400, now)).toMatch(/^Sep 1[56]$/);
  });
  it('long dates use the commit time zone', () => {
    // 2020-12-03T16:18:49Z recorded at +01:00.
    expect(longDate(1607012329, 60)).toBe('December 3, 2020 at 17:18:49 GMT+1');
    expect(longDate(1607012329, 0)).toBe('December 3, 2020 at 16:18:49 GMT');
    expect(longDate(1607012329, -330)).toBe('December 3, 2020 at 10:48:49 GMT-5:30');
  });
  it('initials', () => {
    expect(initials('Slava Pestov')).toBe('SP');
    expect(initials('swift-ci')).toBe('SC');
    expect(initials('jenkins')).toBe('J');
    expect(initials('  ')).toBe('?');
  });
  it('sizes and paths', () => {
    expect(fileSize(512)).toBe('512 B');
    expect(fileSize(275456)).toBe('269 KB');
    expect(fileSize(1536)).toBe('1.5 KB');
    expect(shortSha('c133e13efda6fe9')).toBe('c133e13');
    expect(baseName('a/b/c.txt')).toBe('c.txt');
    expect(dirName('a/b/c.txt')).toBe('a/b');
    expect(dirName('c.txt')).toBe('');
    expect(tildePath('/Users/me/code/x', '/Users/me')).toBe('~/code/x');
    expect(tildePath('/Users/meow/x', '/Users/me')).toBe('/Users/meow/x');
  });
});
