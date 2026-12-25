import { describe, expect, it } from 'vitest';
import type { RepoTab } from './repo/repo.svelte';
import { Tabs, tabTitle } from './tabs.svelte';

const fakeRepo = (path: string) => ({ info: { path }, title: path }) as unknown as RepoTab;

describe('Tabs', () => {
  it('opens and activates a manager tab', () => {
    const t = new Tabs();
    const a = t.openManager();
    expect(t.active).toEqual(a);
    expect(tabTitle(a)).toBe('Repository Manager');
  });

  it('selects the neighbor when the active tab closes', () => {
    const t = new Tabs();
    const a = t.openManager();
    const b = t.openManager();
    const c = t.openManager();
    t.activate(b.id);
    t.close(b.id);
    expect(t.activeId).toBe(c.id);
    t.close(c.id);
    expect(t.activeId).toBe(a.id);
  });

  it('keeps the active tab when another one closes', () => {
    const t = new Tabs();
    const a = t.openManager();
    const b = t.openManager();
    t.close(a.id);
    expect(t.activeId).toBe(b.id);
  });

  it('always keeps one tab open', () => {
    const t = new Tabs();
    const a = t.openManager();
    expect(t.close(a.id)).toEqual(a);
    expect(t.list).toHaveLength(1);
    expect(t.activeId).toBe(t.list[0].id);
  });

  it('a repository replaces the active manager tab', () => {
    const t = new Tabs();
    t.openManager();
    const r = t.addRepo(fakeRepo('/x'));
    expect(t.list).toHaveLength(1);
    expect(t.active).toEqual(r);
    // From a repository tab, the next one opens alongside.
    t.addRepo(fakeRepo('/y'));
    expect(t.list).toHaveLength(2);
    expect(t.findRepo('/x')).toEqual(r);
    expect(t.repos.map((r) => r.info.path)).toEqual(['/x', '/y']);
  });

  it('moves a tab to another place, keeping the active one', () => {
    const t = new Tabs();
    const [a, b, c] = [t.openManager(), t.openManager(), t.openManager()];
    t.activate(b.id);
    t.move(a.id, 2);
    expect(t.list.map((x) => x.id)).toEqual([b.id, c.id, a.id]);
    t.move(a.id, -5);
    expect(t.list.map((x) => x.id)).toEqual([a.id, b.id, c.id]);
    expect(t.activeId).toBe(b.id);
  });
});
