import { Link } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useId, useState } from 'react';

import type { Errors } from '@/lib/form';
import type { Choice } from '@/types';

type Base = { label?: string; hint?: ReactNode; error?: string; name?: string; wide?: boolean };

function Field({ id, label, hint, error, wide, children }: Base & { id?: string; children: ReactNode }) {
    return (
        <div className={`flex min-w-0 flex-col gap-1.5 ${wide ? 'sm:col-span-2' : ''}`}>
            {label &&
                (id ? (
                    <label htmlFor={id} className="text-sm font-medium">
                        {label}
                    </label>
                ) : (
                    <span className="text-sm font-medium">{label}</span>
                ))}
            {children}
            {error && <span className="nm-error">{error}</span>}
            {hint && <span className="nm-muted text-xs">{hint}</span>}
        </div>
    );
}

export function Group(props: Base & { children: ReactNode }) {
    return (
        <fieldset className={`min-w-0 ${props.wide ? 'sm:col-span-2' : ''}`}>
            {props.label && <legend className="mb-1.5 text-sm font-medium">{props.label}</legend>}
            <Field {...props} label={undefined} />
        </fieldset>
    );
}

type InputProps = Base & {
    value: string | number | null;
    onChange: (value: string) => void;
    type?: 'text' | 'email' | 'password' | 'url' | 'number' | 'time' | 'search';
    placeholder?: string;
    required?: boolean;
    min?: number;
    max?: number;
    mono?: boolean;
    autoComplete?: string;
    ariaLabel?: string;
};

export function Input({
    label,
    hint,
    error,
    wide,
    mono,
    ariaLabel,
    value,
    onChange,
    type = 'text',
    ...rest
}: InputProps) {
    const id = useId();
    return (
        <Field id={id} label={label} hint={hint} error={error} wide={wide}>
            <input
                id={id}
                {...rest}
                type={type}
                aria-label={ariaLabel}
                aria-invalid={Boolean(error)}
                className={`nm-input ${mono ? 'font-mono' : ''}`}
                value={value ?? ''}
                onChange={(event) => onChange(event.target.value)}
            />
        </Field>
    );
}

const canMaskWithCss = () => typeof CSS !== 'undefined' && CSS.supports('-webkit-text-security', 'disc');

/** A text input whose value stays masked until it is focused or revealed. */
export function SecretInput({
    value,
    onChange,
    ariaLabel,
    placeholder,
}: {
    value: string;
    onChange: (value: string) => void;
    ariaLabel: string;
    placeholder?: string;
}) {
    const [revealed, setRevealed] = useState(false);
    const [focused, setFocused] = useState(false);
    const masked = !revealed && !focused;
    const css = canMaskWithCss();

    return (
        <div className="flex min-w-0 items-start gap-1">
            <input
                type={masked && !css ? 'password' : 'text'}
                aria-label={ariaLabel}
                placeholder={placeholder}
                autoComplete={css ? 'off' : 'new-password'}
                spellCheck={false}
                data-1p-ignore
                data-lpignore="true"
                data-masked={masked}
                className={`nm-input min-w-0 flex-1 font-mono ${masked ? 'nm-masked' : ''}`}
                value={value}
                onFocus={() => setFocused(true)}
                onBlur={() => setFocused(false)}
                onChange={(event) => onChange(event.target.value)}
            />
            <button
                type="button"
                className="nm-btn nm-btn-ghost"
                aria-label={`${revealed ? 'Hide' : 'Show'} ${ariaLabel.toLowerCase()}`}
                aria-pressed={revealed}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => {
                    setFocused(false);
                    setRevealed(!revealed);
                }}
            >
                {revealed ? 'Hide' : 'Show'}
            </button>
        </div>
    );
}

export function Textarea({
    label,
    hint,
    error,
    wide,
    mono,
    value,
    onChange,
    rows = 3,
    ...rest
}: Omit<InputProps, 'type' | 'value'> & { value: string | null; rows?: number }) {
    const id = useId();
    return (
        <Field id={id} label={label} hint={hint} error={error} wide={wide}>
            <textarea
                id={id}
                {...rest}
                rows={rows}
                aria-invalid={Boolean(error)}
                className={`nm-input ${mono ? 'font-mono' : ''}`}
                value={value ?? ''}
                onChange={(event) => onChange(event.target.value)}
            />
        </Field>
    );
}

export function Select({
    label,
    hint,
    error,
    wide,
    value,
    onChange,
    options,
    placeholder,
    ariaLabel,
    ...rest
}: Base & {
    value: string | number | null;
    onChange: (value: string) => void;
    options: Choice[];
    placeholder?: string;
    required?: boolean;
    ariaLabel?: string;
}) {
    const id = useId();
    return (
        <Field id={id} label={label} hint={hint} error={error} wide={wide}>
            <select
                id={id}
                {...rest}
                aria-label={ariaLabel}
                aria-invalid={Boolean(error)}
                className="nm-input"
                value={value ?? ''}
                onChange={(event) => onChange(event.target.value)}
            >
                {placeholder !== undefined && <option value="">{placeholder}</option>}
                {options.map((option) => (
                    <option key={option.value} value={option.value}>
                        {option.label}
                    </option>
                ))}
            </select>
        </Field>
    );
}

export function Toggle({
    label,
    hint,
    value,
    onChange,
    wide,
    name,
}: Base & { value: boolean; onChange: (value: boolean) => void }) {
    return (
        <label className={`flex cursor-pointer items-start gap-2.5 text-sm ${wide ? 'sm:col-span-2' : ''}`}>
            <input
                type="checkbox"
                name={name}
                className="mt-0.5 shrink-0"
                checked={value}
                onChange={(event) => onChange(event.target.checked)}
            />
            <span className="flex flex-col gap-0.5">
                <span className="font-medium">{label}</span>
                {hint && <span className="nm-muted text-xs">{hint}</span>}
            </span>
        </label>
    );
}

function toLocal(value: string | null): string {
    if (!value) {
        return '';
    }
    const date = new Date(value);
    return new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

export function DateTimeInput({
    label,
    hint,
    error,
    wide,
    value,
    onChange,
    ...rest
}: Base & { value: string | null; onChange: (value: string | null) => void; required?: boolean }) {
    const id = useId();
    return (
        <Field id={id} label={label} hint={hint} error={error} wide={wide}>
            <input
                id={id}
                {...rest}
                type="datetime-local"
                aria-invalid={Boolean(error)}
                className="nm-input"
                value={toLocal(value)}
                onChange={(event) => onChange(event.target.value ? new Date(event.target.value).toISOString() : null)}
            />
        </Field>
    );
}

export function TagsInput({
    label,
    hint,
    error,
    wide,
    name,
    value,
    onChange,
    suggestions = [],
    placeholder = 'Type and press Enter',
}: Base & { value: string[]; onChange: (value: string[]) => void; suggestions?: string[]; placeholder?: string }) {
    const id = useId();
    const [draft, setDraft] = useState('');

    const commit = (text: string) => {
        const added = text
            .split(/[,\n]/)
            .map((tag) => tag.trim())
            .filter(Boolean);
        if (added.length > 0) {
            onChange([...new Set([...value, ...added])]);
        }
        setDraft('');
    };

    return (
        <Field id={id} label={label} hint={hint} error={error} wide={wide}>
            <div className="nm-input flex flex-wrap items-center gap-1.5" aria-invalid={Boolean(error)}>
                {value.map((tag) => (
                    <span
                        key={tag}
                        className="inline-flex items-center gap-1 rounded-md bg-nm-celadon/12 py-0.5 pr-1 pl-2 text-xs text-nm-celadon-mid"
                    >
                        {tag}
                        <button
                            type="button"
                            aria-label={`Remove ${tag}`}
                            className="px-1 hover:text-white"
                            onClick={() => onChange(value.filter((other) => other !== tag))}
                        >
                            ×
                        </button>
                    </span>
                ))}
                <input
                    id={id}
                    name={name}
                    list={`${id}-list`}
                    className="min-w-32 flex-1 bg-transparent outline-none placeholder:text-nm-cream/35"
                    value={draft}
                    placeholder={value.length ? '' : placeholder}
                    onChange={(event) => {
                        const text = event.target.value;
                        const picked = (event.nativeEvent as InputEvent).inputType !== 'insertText';
                        if (text.includes(',') || (picked && suggestions.includes(text))) {
                            commit(text);
                        } else {
                            setDraft(text);
                        }
                    }}
                    onBlur={() => commit(draft)}
                    onKeyDown={(event) => {
                        if (event.key === 'Enter') {
                            event.preventDefault();
                            commit(draft);
                        } else if (event.key === 'Backspace' && !draft && value.length) {
                            onChange(value.slice(0, -1));
                        }
                    }}
                />
                <datalist id={`${id}-list`}>
                    {suggestions
                        .filter((tag) => !value.includes(tag))
                        .map((tag) => (
                            <option key={tag} value={tag} />
                        ))}
                </datalist>
            </div>
        </Field>
    );
}

export function MultiSelect({
    value,
    onChange,
    options,
    empty = 'Nothing to choose from.',
    ...rest
}: Base & { value: string[]; onChange: (value: string[]) => void; options: Choice[]; empty?: ReactNode }) {
    const [search, setSearch] = useState('');
    const shown = options.filter((option) => option.label.toLowerCase().includes(search.toLowerCase()));

    return (
        <Group {...rest}>
            {options.length === 0 ? (
                <p className="nm-muted text-sm">{empty}</p>
            ) : (
                <div className="rounded-lg border border-nm-celadon/20 bg-nm-void">
                    {options.length > 8 && (
                        <input
                            type="search"
                            aria-label={`Search ${rest.label ?? 'options'}`}
                            placeholder="Search"
                            className="w-full border-b border-nm-celadon/15 bg-transparent px-3 py-2 text-sm outline-none"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            onKeyDown={(event) => event.key === 'Enter' && event.preventDefault()}
                        />
                    )}
                    <div className="max-h-56 overflow-y-auto p-1.5">
                        {shown.map((option) => (
                            <label
                                key={option.value}
                                className="flex cursor-pointer items-center gap-2.5 rounded-md px-2 py-1.5 text-sm hover:bg-nm-celadon/8"
                            >
                                <input
                                    type="checkbox"
                                    checked={value.includes(option.value)}
                                    onChange={(event) =>
                                        onChange(
                                            event.target.checked
                                                ? [...value, option.value]
                                                : value.filter((other) => other !== option.value),
                                        )
                                    }
                                />
                                {option.label}
                            </label>
                        ))}
                        {shown.length === 0 && <p className="nm-muted px-2 py-1.5 text-sm">No matches.</p>}
                    </div>
                </div>
            )}
        </Group>
    );
}

export function Grid({ children }: { children: ReactNode }) {
    return <div className="grid gap-5 sm:grid-cols-2">{children}</div>;
}

export function ResourceForm({
    form,
    submitLabel,
    cancel,
    readOnly,
    children,
}: {
    form: { submit: (event: FormEvent) => void; processing: boolean; errors: Errors };
    submitLabel: string;
    cancel: string;
    readOnly?: boolean;
    children: ReactNode;
}) {
    const messages = [...new Set(Object.values(form.errors).filter(Boolean))];

    return (
        <form onSubmit={form.submit} className="flex flex-col gap-6">
            <fieldset disabled={readOnly} className="flex min-w-0 flex-col gap-6">
                {children}
            </fieldset>
            {messages.length > 0 && (
                <div role="alert" className="rounded-xl border border-nm-down/40 bg-nm-down/10 px-4 py-3 text-sm">
                    <p className="font-medium">Check these fields and try again.</p>
                    <ul className="mt-1 list-disc pl-5 text-[#ffb3b1]">
                        {messages.map((message) => (
                            <li key={message}>{message}</li>
                        ))}
                    </ul>
                </div>
            )}
            {!readOnly && (
                <div className="flex items-center gap-2">
                    <button type="submit" className="nm-btn nm-btn-primary" disabled={form.processing}>
                        {form.processing ? 'Saving…' : submitLabel}
                    </button>
                    <Link href={cancel} className="nm-btn nm-btn-ghost">
                        Cancel
                    </Link>
                </div>
            )}
        </form>
    );
}
