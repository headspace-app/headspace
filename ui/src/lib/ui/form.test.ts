import { describe, expect, it } from 'vitest';
import { initialValues, problem, type FormSpec } from './form.svelte';

const spec: FormSpec = {
  title: 'New Branch',
  ok: 'Create',
  fields: [
    { kind: 'text', key: 'name', label: 'Name', required: true },
    { kind: 'checkbox', key: 'checkout', label: 'Check out', value: true },
    { kind: 'select', key: 'mode', label: 'Mode', value: 'merge', options: [{ value: 'merge', label: 'Merge' }] },
  ],
  validate: (v) => (String(v.name).includes(' ') ? 'No spaces.' : null),
};

describe('form', () => {
  it('starts with the given values', () => {
    expect(initialValues(spec.fields)).toEqual({ name: '', checkout: true, mode: 'merge' });
  });
  it('reports required fields, then custom checks', () => {
    expect(problem(spec, { name: ' ' })).toBe('Name is required.');
    expect(problem(spec, { name: 'a b' })).toBe('No spaces.');
    expect(problem(spec, { name: 'ab' })).toBeNull();
  });
});
