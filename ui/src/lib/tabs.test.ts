import { describe, expect, it } from 'vitest';
import { Tabs } from './tabs.svelte';

describe('Tabs', () => {
  it('opens and activates a manager tab', () => {
    const t = new Tabs();
    const a = t.openManager();
    expect(t.active).toEqual(a);
    expect(a.title).toBe('Repository Manager');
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
    t.close(a.id);
    expect(t.list).toHaveLength(1);
    expect(t.activeId).toBe(t.list[0].id);
  });
});
