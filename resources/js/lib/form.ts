import { router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

export type Errors = Record<string, string | undefined>;

/** The first error for a field or any of its items. */
export function errorFor(errors: Errors, name: string): string | undefined {
    return errors[name] ?? Object.entries(errors).find(([key]) => key.startsWith(`${name}.`))?.[1];
}

export function useResourceForm<T extends Record<string, unknown>>(
    base: string,
    id: string | number | null | undefined,
    initial: T,
    transform?: (data: T) => object,
) {
    const form = useForm(initial as never);
    const data = form.data as unknown as T;
    const errors = form.errors as Errors;

    const set = <K extends keyof T>(key: K, value: T[K]) =>
        form.setData(((previous: T) => ({ ...previous, [key]: value })) as never);
    const patch = (values: Partial<T>) => form.setData(((previous: T) => ({ ...previous, ...values })) as never);

    const submit = (event?: FormEvent) => {
        event?.preventDefault();
        if (transform) {
            form.transform(transform as never);
        }
        form.submit(id ? 'put' : 'post', id ? `${base}/${id}` : base, { preserveScroll: true });
    };

    const bind = <K extends keyof T & string>(key: K) => ({
        name: key,
        value: data[key] as never,
        onChange: ((value: T[K]) => set(key, value)) as never,
        error: errorFor(errors, key),
    });

    return { data, errors, set, patch, bind, submit, processing: form.processing, reset: form.reset };
}

export function applyFilters(path: string, filters: Record<string, string | null>) {
    const query = Object.fromEntries(
        Object.entries(filters).filter((entry): entry is [string, string] => Boolean(entry[1])),
    );
    router.get(path, query, { preserveState: true, preserveScroll: true, replace: true });
}
