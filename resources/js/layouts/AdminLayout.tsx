import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import type { SharedProps } from '../types';

const NAV = [
    { href: '/admin/monitors', label: 'Monitors' },
    { href: '/admin/history', label: 'History' },
    { href: '/admin/status-pages', label: 'Status Pages' },
    { href: '/admin/incidents', label: 'Incidents' },
    { href: '/admin/scheduled-reports', label: 'Reports' },
    { href: '/admin/maintenance', label: 'Maintenance' },
    { href: '/admin/settings', label: 'Settings' },
];

export default function AdminLayout({ children, title }: { children: ReactNode; title?: string }) {
    const page = usePage<SharedProps>();
    const { auth, nominal, flash, name } = page.props;
    const path = typeof window !== 'undefined' ? window.location.pathname : '';
    const toast = typeof flash?.toast === 'string' ? flash.toast : null;

    return (
        <div className="min-h-screen text-nm-cream">
            <header className="sticky top-0 z-40 border-b border-nm-celadon/15 bg-nm-void/88 backdrop-blur">
                <div className="mx-auto flex max-w-7xl items-center gap-6 px-4 py-3 sm:px-6">
                    <Link href="/admin/monitors" className="flex items-center gap-2 font-semibold tracking-tight">
                        <img src="/images/logo.svg" alt="" className="h-7 w-7" />
                        <span>{name || 'Nominal'}</span>
                    </Link>
                    <nav className="hidden flex-1 items-center gap-1 lg:flex">
                        {NAV.map((item) => {
                            const active = path === item.href || path.startsWith(`${item.href}/`);
                            return (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    className={`rounded-md px-3 py-1.5 text-sm transition ${
                                        active
                                            ? 'bg-nm-celadon/18 text-nm-cream'
                                            : 'text-nm-cream/70 hover:bg-nm-celadon/10 hover:text-nm-cream'
                                    }`}
                                >
                                    {item.label}
                                </Link>
                            );
                        })}
                    </nav>
                    <div className="ml-auto flex items-center gap-3 text-sm text-nm-cream/70">
                        {nominal.apiManaged && (
                            <span className="rounded-full border border-nm-mist/40 px-2 py-0.5 text-xs text-nm-mist">
                                API managed
                            </span>
                        )}
                        {auth.user && <span className="hidden sm:inline">{auth.user.email}</span>}
                        {auth.interfaceAuth === 'login' && auth.user && (
                            <Link
                                href="/admin/logout"
                                method="post"
                                as="button"
                                className="nm-btn nm-btn-ghost !py-1.5 !text-sm"
                            >
                                Log out
                            </Link>
                        )}
                    </div>
                </div>
                <nav className="flex gap-1 overflow-x-auto border-t border-nm-celadon/10 px-4 py-2 lg:hidden">
                    {NAV.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            className="shrink-0 rounded-md px-3 py-1 text-sm text-nm-cream/80 hover:bg-nm-celadon/10"
                        >
                            {item.label}
                        </Link>
                    ))}
                </nav>
            </header>

            <main className="mx-auto max-w-7xl px-4 py-8 sm:px-6">
                {title && (
                    <div className="mb-6">
                        <h1 className="text-3xl font-semibold tracking-tight text-nm-cream">{title}</h1>
                    </div>
                )}
                {toast && (
                    <div
                        className="mb-4 rounded-lg border border-nm-celadon/30 bg-nm-celadon/10 px-4 py-3 text-sm"
                        role="status"
                    >
                        {toast}
                    </div>
                )}
                {children}
            </main>
        </div>
    );
}
