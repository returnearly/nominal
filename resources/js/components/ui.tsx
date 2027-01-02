import { Link, router } from '@inertiajs/react';
import { type ReactNode, useEffect, useRef, useState } from 'react';

import { ago, dateTime } from '@/lib/format';
import type { MonitorStatus, Paginated } from '@/types';

export const API_MANAGED_NOTICE =
    'Monitors and notification channels are managed through the API. Create, edit, and delete are turned off in the admin.';

const COLORS: Record<string, string> = {
    success: 'bg-nm-celadon/12 text-nm-celadon',
    danger: 'bg-nm-down/15 text-[#ff8f8c]',
    warning: 'bg-nm-amber/15 text-nm-amber',
    info: 'bg-nm-mist/15 text-nm-mist',
    purple: 'bg-nm-violet/15 text-nm-violet',
    gray: 'bg-white/8 text-nm-cream/70',
};

export function Badge({ color = 'gray', children }: { color?: string; children: ReactNode }) {
    return (
        <span
            className={`inline-flex items-center gap-1.5 rounded-md px-2 py-0.5 text-xs font-medium whitespace-nowrap ${COLORS[color] ?? COLORS.gray}`}
        >
            {children}
        </span>
    );
}

export const STATUS: Record<MonitorStatus, { label: string; color: string; dot: string; text: string }> = {
    up: { label: 'Up', color: 'success', dot: 'bg-nm-celadon', text: 'text-nm-celadon' },
    down: { label: 'Down', color: 'danger', dot: 'bg-nm-down', text: 'text-[#ff8f8c]' },
    maintenance: { label: 'Maintenance', color: 'warning', dot: 'bg-nm-amber', text: 'text-nm-amber' },
    pending: { label: 'Pending', color: 'gray', dot: 'bg-nm-cream/50', text: 'text-nm-cream/70' },
    paused: { label: 'Paused', color: 'purple', dot: 'bg-nm-violet', text: 'text-nm-violet' },
};

export function StatusBadge({ status }: { status: MonitorStatus }) {
    const { label, color, dot } = STATUS[status];
    return (
        <Badge color={color}>
            <span className={`size-1.5 rounded-full ${dot}`} />
            {label}
        </Badge>
    );
}

export function Time({ value, fallback }: { value: string | null; fallback?: string }) {
    if (!value) {
        return <span className="nm-muted">{fallback ?? 'Never'}</span>;
    }
    return (
        <time dateTime={value} title={dateTime(value, true)} className="whitespace-nowrap">
            {ago(value)}
        </time>
    );
}

export function Notice({ tone = 'info', children }: { tone?: 'info' | 'warning' | 'danger'; children: ReactNode }) {
    const tones = {
        info: 'border-nm-mist/30 bg-nm-mist/8',
        warning: 'border-nm-amber/35 bg-nm-amber/8',
        danger: 'border-nm-down/40 bg-nm-down/10',
    };
    return <div className={`rounded-xl border px-4 py-3 text-sm ${tones[tone]}`}>{children}</div>;
}

export function Panel({
    title,
    description,
    actions,
    children,
    flush,
}: {
    title?: string;
    description?: ReactNode;
    actions?: ReactNode;
    children?: ReactNode;
    flush?: boolean;
}) {
    return (
        <section className="nm-panel">
            {title && (
                <div className={`flex flex-wrap items-start justify-between gap-3 p-5 ${children ? 'pb-0' : ''}`}>
                    <div>
                        <h2 className="font-semibold">{title}</h2>
                        {description && <p className="nm-muted mt-1 text-sm">{description}</p>}
                    </div>
                    {actions}
                </div>
            )}
            {children && <div className={flush ? (title ? 'pt-3' : '') : 'p-5'}>{children}</div>}
        </section>
    );
}

export function Empty({ children }: { children: ReactNode }) {
    return <div className="nm-muted px-6 py-12 text-center text-sm">{children}</div>;
}

export function Table({ columns, empty, children }: { columns: string[]; empty?: ReactNode; children: ReactNode[] }) {
    if (children.length === 0) {
        return (
            <div className="nm-panel">
                <Empty>{empty ?? 'Nothing here yet.'}</Empty>
            </div>
        );
    }
    return (
        <div className="nm-panel overflow-x-auto">
            <table className="nm-table">
                <thead>
                    <tr>
                        {columns.map((column, index) => (
                            <th key={index} scope="col">
                                {column}
                            </th>
                        ))}
                    </tr>
                </thead>
                <tbody>{children}</tbody>
            </table>
        </div>
    );
}

export function RowActions({ children }: { children: ReactNode }) {
    return (
        <td>
            <div className="flex items-center justify-end gap-2">{children}</div>
        </td>
    );
}

export function Pagination({ page }: { page: Paginated<unknown> }) {
    if (!page.prev_page_url && !page.next_page_url) {
        return null;
    }
    const link = (href: string | null, label: string) =>
        href ? (
            <Link href={href} className="nm-btn nm-btn-ghost nm-btn-sm">
                {label}
            </Link>
        ) : (
            <button type="button" className="nm-btn nm-btn-ghost nm-btn-sm" disabled>
                {label}
            </button>
        );

    return (
        <nav aria-label="Pagination" className="flex items-center justify-between gap-3 text-sm">
            <span className="nm-muted">
                {page.from}–{page.to}
                {page.total != null && ` of ${page.total}`}
            </span>
            <div className="flex gap-2">
                {link(page.prev_page_url, 'Previous')}
                {link(page.next_page_url, 'Next')}
            </div>
        </nav>
    );
}

export function Modal({
    open,
    title,
    onClose,
    children,
}: {
    open: boolean;
    title: string;
    onClose: () => void;
    children: ReactNode;
}) {
    const ref = useRef<HTMLDialogElement>(null);

    useEffect(() => {
        const dialog = ref.current;
        if (open && dialog && !dialog.open) {
            dialog.showModal();
        } else if (!open && dialog?.open) {
            dialog.close();
        }
    }, [open]);

    return (
        <dialog
            ref={ref}
            // The close event arrives after a programmatic close has already rendered.
            onClose={() => open && onClose()}
            aria-label={title}
            className="nm-panel m-auto w-[min(28rem,calc(100vw-2rem))] p-6 text-left whitespace-normal text-nm-cream"
        >
            {open && (
                <div className="flex flex-col gap-4">
                    <h2 className="text-lg font-semibold">{title}</h2>
                    {children}
                </div>
            )}
        </dialog>
    );
}

type ActionProps = {
    href: string;
    method?: 'post' | 'delete';
    label: string;
    confirm?: { title: string; body?: string };
    variant?: 'ghost' | 'danger' | 'primary';
    small?: boolean;
};

export function Action({ href, method = 'post', label, confirm, variant = 'ghost', small }: ActionProps) {
    const [open, setOpen] = useState(false);
    const [busy, setBusy] = useState(false);

    const run = () =>
        router.visit(href, {
            method,
            preserveScroll: true,
            onStart: () => setBusy(true),
            onFinish: () => {
                setBusy(false);
                setOpen(false);
            },
        });

    return (
        <>
            <button
                type="button"
                className={`nm-btn nm-btn-${variant} ${small ? 'nm-btn-sm' : ''}`}
                disabled={busy}
                onClick={() => (confirm ? setOpen(true) : run())}
            >
                {label}
            </button>
            {confirm && (
                <Modal open={open} title={confirm.title} onClose={() => setOpen(false)}>
                    <p className="nm-muted text-sm">{confirm.body ?? 'This cannot be undone.'}</p>
                    <div className="flex justify-end gap-2">
                        <button type="button" className="nm-btn nm-btn-ghost" onClick={() => setOpen(false)}>
                            Cancel
                        </button>
                        <button
                            type="button"
                            className={`nm-btn ${variant === 'danger' ? 'nm-btn-danger-solid' : 'nm-btn-primary'}`}
                            disabled={busy}
                            onClick={run}
                        >
                            {label}
                        </button>
                    </div>
                </Modal>
            )}
        </>
    );
}

export function DeleteAction({
    href,
    name,
    small,
    body,
}: {
    href: string;
    name: string;
    small?: boolean;
    body?: string;
}) {
    return (
        <Action
            href={href}
            method="delete"
            label="Delete"
            variant="danger"
            small={small}
            confirm={{ title: `Delete ${name}?`, body }}
        />
    );
}

export function CopyButton({ value, label = 'Copy' }: { value: string; label?: string }) {
    const [copied, setCopied] = useState(false);

    const copy = async () => {
        if (navigator.clipboard) {
            await navigator.clipboard.writeText(value);
        } else {
            // The Clipboard API needs a secure context, and self-hosted installs often run on plain HTTP.
            const area = document.createElement('textarea');
            area.value = value;
            (document.querySelector('dialog[open]') ?? document.body).append(area);
            area.select();
            document.execCommand('copy');
            area.remove();
        }
        setCopied(true);
        setTimeout(() => setCopied(false), 1500);
    };

    return (
        <button type="button" className="nm-btn nm-btn-ghost nm-btn-sm" onClick={() => void copy()}>
            {copied ? 'Copied' : label}
        </button>
    );
}

export function CopyField({ label, value }: { label: string; value: string }) {
    return (
        <div className="flex flex-col gap-1.5">
            <span className="text-sm font-medium">{label}</span>
            <div className="flex items-center gap-2">
                <input className="nm-input font-mono text-xs" readOnly value={value} aria-label={label} />
                <CopyButton value={value} />
            </div>
        </div>
    );
}
