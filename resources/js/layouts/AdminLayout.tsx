import { Head, Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useSyncExternalStore } from 'react';

import { useDownFavicon } from '@/lib/favicon';
import type { Toast } from '@/types';

const NAV = [
    { href: '/admin/monitors', label: 'Monitors' },
    { href: '/admin/history', label: 'History' },
    { href: '/admin/status-pages', label: 'Status pages' },
    { href: '/admin/incidents', label: 'Incidents' },
    { href: '/admin/maintenance', label: 'Maintenance' },
    { href: '/admin/scheduled-reports', label: 'Reports' },
    { href: '/admin/settings', label: 'Settings' },
];

const SETTINGS = [
    { href: '/admin/settings', label: 'General' },
    { href: '/admin/settings/channels', label: 'Notification channels' },
    { href: '/admin/settings/probes', label: 'Probes' },
    { href: '/admin/settings/users', label: 'Users' },
];

// Toasts outlive the layout, which remounts on every page change.
let toast: (Toast & { id: number }) | null = null;
let counter = 0;
const listeners = new Set<() => void>();

function show(next: Toast | null) {
    toast = next && { ...next, id: ++counter };
    listeners.forEach((listener) => listener());
}

if (typeof window !== 'undefined') {
    router.on('flash', (event) => {
        if (event.detail.flash.toast) {
            show(event.detail.flash.toast);
        }
    });
}

function subscribe(listener: () => void) {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

function Toaster() {
    const current = useSyncExternalStore(
        subscribe,
        () => toast,
        () => null,
    );

    useEffect(() => {
        if (current?.kind !== 'success') {
            return;
        }
        const timer = setTimeout(() => show(null), 4000);
        return () => clearTimeout(timer);
    }, [current]);

    if (!current) {
        return null;
    }

    return (
        <div
            key={current.id}
            role={current.kind === 'error' ? 'alert' : 'status'}
            className={`fixed right-4 bottom-4 z-50 flex max-w-md items-start gap-3 rounded-xl border bg-nm-forest px-4 py-3 text-sm shadow-2xl ${
                current.kind === 'error' ? 'border-nm-down/60' : 'border-nm-celadon/40'
            }`}
        >
            <span
                className={`mt-1.5 size-2 shrink-0 rounded-full ${current.kind === 'error' ? 'bg-nm-down' : 'bg-nm-celadon'}`}
            />
            <span className="break-words">{current.message}</span>
            <button type="button" aria-label="Dismiss" className="nm-muted px-1" onClick={() => show(null)}>
                ×
            </button>
        </div>
    );
}

const within = (path: string, href: string) => path === href || path.startsWith(`${href}/`);

export default function AdminLayout({
    children,
    title,
    subtitle,
    actions,
    back,
    narrow,
    downCount = 0,
}: {
    children: ReactNode;
    title: string;
    subtitle?: ReactNode;
    actions?: ReactNode;
    back?: { href: string; label: string };
    narrow?: boolean;
    downCount?: number;
}) {
    const { props, url } = usePage();
    const { auth, nominal } = props;
    const path = url.split('?')[0];
    useDownFavicon(downCount);

    return (
        <div className="min-h-screen text-nm-cream">
            <Head title={downCount > 0 ? `(${downCount} down) ${title}` : title} />
            <header className="sticky top-0 z-40 border-b border-nm-celadon/15 bg-nm-void/90 backdrop-blur">
                <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3 sm:px-6">
                    <Link href="/admin/monitors" className="flex items-center gap-2 font-semibold tracking-tight">
                        <img
                            src={downCount > 0 ? '/images/logo-down.svg' : '/images/logo.svg'}
                            alt=""
                            className="size-7"
                        />
                        <span>Nominal</span>
                    </Link>
                    <nav
                        aria-label="Main"
                        className="order-last -mx-1 flex w-full items-center gap-1 overflow-x-auto lg:order-none lg:mx-0 lg:w-auto lg:flex-1"
                    >
                        {NAV.map((item) => {
                            const active = within(path, item.href);
                            return (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    aria-current={active ? 'page' : undefined}
                                    className={`shrink-0 rounded-md px-3 py-1.5 text-sm transition ${
                                        active
                                            ? 'bg-nm-celadon/15 font-medium text-nm-cream'
                                            : 'text-nm-cream/65 hover:bg-nm-celadon/8 hover:text-nm-cream'
                                    }`}
                                >
                                    {item.label}
                                </Link>
                            );
                        })}
                    </nav>
                    <div className="ml-auto flex items-center gap-3 text-sm text-nm-cream/65">
                        {nominal.apiManaged && (
                            <span className="rounded-md border border-nm-mist/40 px-2 py-0.5 text-xs text-nm-mist">
                                API managed
                            </span>
                        )}
                        {auth.user && auth.interfaceAuth !== 'none' && (
                            <span className="hidden sm:inline">{auth.user.email}</span>
                        )}
                        {auth.interfaceAuth === 'login' && auth.user && (
                            <Link
                                href="/admin/logout"
                                method="post"
                                as="button"
                                className="nm-btn nm-btn-ghost nm-btn-sm"
                            >
                                Log out
                            </Link>
                        )}
                    </div>
                </div>
            </header>

            <main className="mx-auto flex max-w-7xl flex-col gap-6 px-4 py-8 sm:px-6">
                {within(path, '/admin/settings') && (
                    <nav aria-label="Settings" className="flex gap-5 overflow-x-auto border-b border-nm-celadon/15">
                        {SETTINGS.map((item) => {
                            const active =
                                item.href === '/admin/settings' ? path === item.href : within(path, item.href);
                            return (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    aria-current={active ? 'page' : undefined}
                                    className={`shrink-0 border-b-2 pb-2.5 text-sm ${
                                        active
                                            ? 'border-nm-celadon font-medium'
                                            : 'border-transparent text-nm-cream/60 hover:text-nm-cream'
                                    }`}
                                >
                                    {item.label}
                                </Link>
                            );
                        })}
                    </nav>
                )}
                <div className={`flex w-full flex-col gap-6 ${narrow ? 'max-w-4xl' : ''}`}>
                    <div className="flex flex-wrap items-end justify-between gap-4">
                        <div className="min-w-0">
                            {back && (
                                <Link href={back.href} className="nm-muted mb-2 inline-block text-sm hover:text-white">
                                    ← {back.label}
                                </Link>
                            )}
                            <h1 className="text-2xl font-semibold tracking-tight break-words">{title}</h1>
                            {subtitle && <div className="nm-muted mt-2 text-sm">{subtitle}</div>}
                        </div>
                        {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
                    </div>
                    {children}
                </div>
            </main>
            <Toaster />
        </div>
    );
}
