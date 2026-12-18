// One dialog for the many small forms (new branch, rename, tag, remote, pull, push, merge…):
// `form()` opens it with the given fields and resolves with the values, or null on cancel.
// FormDialog.svelte (mounted once in App) renders whatever is queued here.

export type FieldValue = string | boolean;

export type Field =
  | { kind: 'text'; key: string; label: string; value?: string; placeholder?: string; required?: boolean; mono?: boolean }
  | { kind: 'textarea'; key: string; label: string; value?: string; placeholder?: string }
  | { kind: 'checkbox'; key: string; label: string; value?: boolean; hint?: string }
  | { kind: 'select'; key: string; label: string; value: string; options: { value: string; label: string }[] }
  /** Read-only text, e.g. "Start point: main". */
  | { kind: 'info'; key: string; label: string; value: string };

export interface FormSpec {
  title: string;
  message?: string;
  fields: Field[];
  ok: string;
  /** Red OK button (destructive). */
  danger?: boolean;
  /** Return an error message to keep the dialog open. */
  validate?: (values: Record<string, FieldValue>) => string | null;
}

export type FormValues = Record<string, FieldValue>;

interface Pending {
  spec: FormSpec;
  resolve: (values: FormValues | null) => void;
}

class FormState {
  current = $state<Pending | null>(null);
}

export const formState = new FormState();

export function form(spec: FormSpec): Promise<FormValues | null> {
  // A newer form replaces one still open (it is cancelled).
  formState.current?.resolve(null);
  return new Promise((resolve) => (formState.current = { spec, resolve }));
}

/** Initial values for a form's fields. */
export function initialValues(fields: Field[]): FormValues {
  const out: FormValues = {};
  for (const f of fields) {
    out[f.key] = f.kind === 'checkbox' ? (f.value ?? false) : (f.value ?? '');
  }
  return out;
}

/** The first problem with the values: a required text field left empty, or `validate`. */
export function problem(spec: FormSpec, values: FormValues): string | null {
  for (const f of spec.fields) {
    if (f.kind === 'text' && f.required && !String(values[f.key] ?? '').trim()) return `${f.label} is required.`;
  }
  return spec.validate?.(values) ?? null;
}
