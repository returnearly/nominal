import { Head, Link, router, usePoll } from '@inertiajs/react';
import { useEffect } from 'react';

import MonitorCard from '../../components/MonitorCard';
import AdminLayout from '../../layouts/AdminLayout';
import type { MonitorCard as MonitorCardData, MonitorStats, MonitorStatus } from '../../types';

const STATS: Array<{ key: keyof MonitorStats; label: string; status: MonitorStatus | 'all' }> = [
    { key: 'up', label: 'Up', status: 'up' },
    { key: 'down', label: 'Down', status: 'down' },
    { key: 'maintenance', label: 'Maintenance', status: 'maintenance' },
    { key: 'pending', label: 'Pending', status: 'pending' },
    { key: 'paused', label: 'Paused', status: 'paused' },
];

type Props = {
    monitors: MonitorCardData[];
    stats: MonitorStats;
    filters: {
        status: string | null;
        type: string | null;
        tag: string | null;
        q: string | null;
    };
    apiManaged: boolean;
};

function setFavicon(downCount: number) {
    if (typeof document === 'undefined') {
        return;
    }
    const link = document.querySelector<HTMLLinkElement>("link[rel='icon']");
    if (!link) {
        return;
    }
    if (downCount <= 0) {
        link.href = '/favicon.svg';
        document.documentElement.classList.remove('nm-monitors-down');
        return;
    }
    const label = downCount > 99 ? '99+' : String(downCount);
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="12" fill="#e11d1d"/><text x="32" y="42" text-anchor="middle" font-size="28" font-family="sans-serif" fill="#fff">${label}</text></svg>`;
    link.href = `data:image/svg+xml,${encodeURIComponent(svg)}`;
    document.documentElement.classList.add('nm-monitors-down');
}

export default function Index({ monitors, stats, filters, apiManaged }: Props) {
    usePoll(10_000, { only: ['monitors', 'stats'] });

    useEffect(() => {
        setFavicon(stats.down);
    }, [stats.down]);

    function filterByStatus(status: MonitorStatus | 'all') {
        router.get(
            '/admin/monitors',
            {
                ...filters,
                status: status === 'all' ? undefined : status,
            },
            { preserveState: true, replace: true },
        );
    }

    return (
        <AdminLayout title="Monitors">
            <Head title="Monitors" />

            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <p className="text-sm text-nm-cream/60">Live endpoint health across every probe.</p>
                {!apiManaged && (
                    <Link href="/admin/monitors/create" className="nm-btn nm-btn-primary">
                        New monitor
                    </Link>
                )}
            </div>

            <div className="mb-6 grid grid-cols-2 gap-3 md:grid-cols-5">
                {STATS.map((stat) => (
                    <button
                        key={stat.key}
                        type="button"
                        onClick={() => filterByStatus(stat.status)}
                        className={`nm-panel rounded-xl px-4 py-3 text-left transition hover:border-nm-celadon/35 ${
                            filters.status === stat.status ? 'border-nm-celadon/50' : ''
                        }`}
                    >
                        <div className="text-xs uppercase tracking-wide text-nm-cream/45">{stat.label}</div>
                        <div className="mt-1 text-2xl font-semibold">{stats[stat.key]}</div>
                    </button>
                ))}
            </div>

            <form
                className="mb-6 flex flex-wrap gap-3"
                onSubmit={(event) => {
                    event.preventDefault();
                    const data = new FormData(event.currentTarget);
                    const field = (name: string) => {
                        const value = data.get(name);
                        return typeof value === 'string' && value !== '' ? value : undefined;
                    };
                    router.get(
                        '/admin/monitors',
                        {
                            q: field('q'),
                            type: field('type'),
                            tag: field('tag'),
                            status: filters.status || undefined,
                        },
                        { preserveState: true, replace: true },
                    );
                }}
            >
                <input
                    className="nm-input max-w-sm"
                    name="q"
                    defaultValue={filters.q ?? ''}
                    placeholder="Search name, target, tags…"
                />
                <input className="nm-input max-w-40" name="type" defaultValue={filters.type ?? ''} placeholder="Type" />
                <input className="nm-input max-w-40" name="tag" defaultValue={filters.tag ?? ''} placeholder="Tag" />
                <button type="submit" className="nm-btn nm-btn-ghost">
                    Filter
                </button>
            </form>

            {monitors.length === 0 ? (
                <div className="nm-panel rounded-xl px-6 py-16 text-center text-nm-cream/60">
                    No monitors match these filters.
                </div>
            ) : (
                <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                    {monitors.map((monitor) => (
                        <MonitorCard key={monitor.id} monitor={monitor} />
                    ))}
                </div>
            )}
        </AdminLayout>
    );
}
