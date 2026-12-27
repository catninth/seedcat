import { useId, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { runAction } from '@/logic/notify_error';
import { api } from '@/lib/api';
import type { PathKind } from '@/lib/types';

interface CheckboxProps {
  checked: boolean | 'indeterminate';
  label: string;
  disabled?: boolean;
  tabIndex?: number;
  onChange: () => void;
}

export function Checkbox({ checked, label, disabled, tabIndex, onChange }: CheckboxProps) {
  return <button type="button" role="checkbox" className="checkbox" aria-checked={checked === 'indeterminate' ? 'mixed' : checked} aria-label={label} disabled={disabled} tabIndex={tabIndex} onClick={event => { event.stopPropagation(); onChange(); }} />;
}

export function SwitchRow({ label, hint, checked, onChange }: { label: string; hint?: string; checked: boolean; onChange: (checked: boolean) => void }) {
  const id = useId();
  return (
    <div className="switch-row">
      <div className="grow">
        <strong id={id}>{label}</strong>
        {hint && <div id={`${id}-hint`} className="muted">{hint}</div>}
      </div>
      <button type="button" role="switch" className="switch" aria-checked={checked} aria-labelledby={id} aria-describedby={hint && `${id}-hint`} onClick={() => onChange(!checked)} />
    </div>
  );
}

interface SegmentedProps<Value extends string> {
  label: string;
  options: readonly { value: Value; label: string; disabled?: boolean }[];
  value: Value | null;
  compact?: boolean;
  onChange: (value: Value) => void;
}

export function Segmented<Value extends string>({ label, options, value, compact, onChange }: SegmentedProps<Value>) {
  return (
    <div role="group" aria-label={label} className={compact ? 'segmented compact' : 'segmented'}>
      {options.map(option => <button key={option.value} type="button" aria-pressed={option.value === value} disabled={option.disabled} onClick={() => onChange(option.value)}>{option.label}</button>)}
    </div>
  );
}

interface TextFieldProps {
  label: string;
  value: string;
  placeholder?: string;
  error?: string | null;
  autoFocus?: boolean;
  onChange: (value: string) => void;
  children?: ReactNode;
}

export function TextField({ label, value, placeholder, error, autoFocus, onChange, children }: TextFieldProps) {
  const id = useId();
  return (
    <div>
      <label htmlFor={id} className="field-label">{label}</label>
      <div className="row">
        <input id={id} type="text" className="field" autoComplete="off" spellCheck={false} data-autofocus={autoFocus || undefined} placeholder={placeholder} value={value} aria-invalid={error ? true : undefined} aria-describedby={`${id}-error`} onChange={event => onChange(event.target.value)} />
        {children}
      </div>
      <div id={`${id}-error`} role="alert" className={error ? 'field-error' : undefined}>{error}</div>
    </div>
  );
}

export function PathField({ kind, ...field }: Omit<TextFieldProps, 'children'> & { kind: PathKind }) {
  const browse = () => runAction(api.pickPath(kind).then(path => { if (path !== null) field.onChange(path); }));
  return <TextField {...field}><button type="button" className="button field-height" onClick={browse}><Icon name="folder" />Tallózás</button></TextField>;
}

export function Progress({ fraction, tone }: { fraction: number; tone?: 'down' | 'error' | 'accent' }) {
  return <div className="progress"><div className={tone} style={{ width: `${Math.min(1, Math.max(0, fraction)) * 100}%` }} /></div>;
}
