import { describe, expect, it } from 'vitest';
import css from '../app.css?raw';
import { resolveTheme } from './theme';

describe('resolveTheme', () => {
  it('follows the system when set to system', () => {
    expect(resolveTheme('system', true)).toBe('dark');
    expect(resolveTheme('system', false)).toBe('light');
  });
  it('uses an explicit choice regardless of the system', () => {
    expect(resolveTheme('light', true)).toBe('light');
    expect(resolveTheme('dark', false)).toBe('dark');
  });
});

describe('theme tokens', () => {
  const tokens = (selector: string) => {
    const block = css.slice(css.indexOf(selector)).match(/\{([^}]*)\}/)![1];
    return new Set([...block.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
  };
  it('light and dark define the same tokens', () => {
    expect([...tokens("[data-theme='dark']")].sort()).toEqual([...tokens(':root')].sort());
  });
});
