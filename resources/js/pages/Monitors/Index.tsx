import { Link, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Select } from '@/components/form';
import { MonitorCard } from '@/components/monitors';
import { API_MANAGED_NOTICE, Empty, Notice, Pagination, STATUS } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { applyFilters } from '@/lib/form';
import type { ListFilters, Choice, MonitorCard as Card, MonitorStats, MonitorStatus, Paginated } from '@/types';

type Filters = ListFilters & { status: string | null; type: string | null; tag: string | null };

const SORTS: Choice[] = [
    { value: 'name:desc', label: 'Name Z–A' },
    { value: 'last_status_changed_at:desc', label: 'Recently changed' },
    { value: 'created_at:desc', label: 'Newest first' },
];

const ORDER: MonitorStatus[] = ['up', 'down', 'maintenance', 'pending', 'paused'];

export default function Index({
    monitors,
    stats,
    filters,
    tags,
    types,
}: {
    monitors: Paginated<Card>;
    stats: MonitorStats;
    filters: Filters;
    tags: string[];
    types: Choice[];
}) {
    const { apiManaged } = usePage().props.nominal;
    const [search, setSearch] = useState(filters.q ?? '');
    const filter = (change: Partial<Filters>) => applyFilters('/admin/monitors', { ...filters, q: search, ...change });
    const filtered = Boolean(filters.status || filters.type || filters.tag || filters.q);

    useEffect(() => {
        if (search.trim() === (filters.q ?? '')) {
            return;
        }
        const timer = setTimeout(() => applyFilters('/admin/monitors', { ...filters, q: search }), 300);
        return () => clearTimeout(timer);
    }, [search, filters]);

    return (
        <AdminLayout
            title="Monitors"
            downCount={stats.down}
            actions={
                !apiManaged && (
                    <Link href="/admin/monitors/create" className="nm-btn nm-btn-primary">
                        New monitor
                    </Link>
                )
            }
        >
            {apiManaged && <Notice>{API_MANAGED_NOTICE}</Notice>}

            <div className="grid grid-cols-2 gap-3 sm:grid-cols-5">
                {ORDER.map((status) => {
                    const active = filters.status === status;
                    return (
                        <button
                            key={status}
                            type="button"
                            aria-pressed={active}
                            onClick={() => filter({ status: active ? null : status })}
                            className={`nm-panel flex flex-col gap-1 px-4 py-3 text-left transition hover:border-nm-celadon/40 ${active ? 'border-nm-celadon/70 bg-nm-forest' : ''}`}
                        >
                            <span className="nm-muted flex items-center gap-2 text-sm">
                                <span className={`size-2 rounded-full ${STATUS[status].dot}`} />
                                {STATUS[status].label}
                            </span>
                            <span
                                className={`text-2xl font-semibold ${stats[status] ? STATUS[status].text : 'text-nm-cream/40'}`}
                            >
                                {stats[status]}
                            </span>
                        </button>
                    );
                })}
            </div>

            <div className="flex flex-wrap items-center gap-3">
                <input
                    type="search"
                    aria-label="Search monitors"
                    placeholder="Search monitors"
                    className="nm-input min-w-56 flex-1"
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                />
                <div className="w-44">
                    <Select
                        ariaLabel="Type"
                        placeholder="All types"
                        options={types}
                        value={filters.type}
                        onChange={(type) => filter({ type })}
                    />
                </div>
                {tags.length > 0 && (
                    <div className="w-44">
                        <Select
                            ariaLabel="Tag"
                            placeholder="All tags"
                            options={tags.map((tag) => ({ value: tag, label: tag }))}
                            value={filters.tag}
                            onChange={(tag) => filter({ tag })}
                        />
                    </div>
                )}
                <div className="w-48">
                    <Select
                        ariaLabel="Sort"
                        placeholder="Name A–Z"
                        options={SORTS}
                        value={filters.sort ? `${filters.sort}:${filters.dir}` : null}
                        onChange={(value) => {
                            const [sort = null, dir = null] = value ? value.split(':') : [];
                            filter({ sort, dir });
                        }}
                    />
                </div>
                {filtered && (
                    <button
                        type="button"
                        className="nm-btn nm-btn-ghost"
                        onClick={() => {
                            setSearch('');
                            applyFilters('/admin/monitors', { sort: filters.sort, dir: filters.dir });
                        }}
                    >
                        Clear filters
                    </button>
                )}
            </div>

            {monitors.data.length === 0 ? (
                <div className="nm-panel">
                    <Empty>
                        {filtered
                            ? 'No monitors match these filters.'
                            : 'No monitors yet. Create one to start checking.'}
                    </Empty>
                </div>
            ) : (
                <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
                    {monitors.data.map((monitor) => (
                        <MonitorCard key={monitor.id} monitor={monitor} />
                    ))}
                </div>
            )}
            <Pagination page={monitors} />
        </AdminLayout>
    );
}
