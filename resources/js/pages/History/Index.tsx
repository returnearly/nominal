import { Head, Link, router, usePoll } from '@inertiajs/react';

import AdminLayout from '../../layouts/AdminLayout';
import type { CheckResultRow } from '../../types';

type Props = {
    results: CheckResultRow[];
    filters: { success: string | null; monitor_id: string | null };
};

export default function Index({ results, filters }: Props) {
    usePoll(10_000, { only: ['results'] });

    return (
        <AdminLayout title="History">
            <Head title="History" />
            <form
                className="mb-4 flex flex-wrap gap-3"
                onSubmit={(event) => {
                    event.preventDefault();
                    const data = new FormData(event.currentTarget);
                    const field = (name: string) => {
                        const value = data.get(name);
                        return typeof value === 'string' && value !== '' ? value : undefined;
                    };
                    router.get(
                        '/admin/history',
                        {
                            success: field('success'),
                            monitor_id: field('monitor_id'),
                        },
                        { preserveState: true, replace: true },
                    );
                }}
            >
                <select className="nm-input max-w-40" name="success" defaultValue={filters.success ?? ''}>
                    <option value="">All results</option>
                    <option value="1">Up</option>
                    <option value="0">Down</option>
                </select>
                <input
                    className="nm-input max-w-xs"
                    name="monitor_id"
                    defaultValue={filters.monitor_id ?? ''}
                    placeholder="Monitor ID"
                />
                <button className="nm-btn nm-btn-ghost" type="submit">
                    Filter
                </button>
            </form>

            <div className="nm-panel overflow-hidden rounded-xl">
                <table className="min-w-full text-left text-sm">
                    <thead className="text-xs uppercase tracking-wide text-nm-cream/45">
                        <tr>
                            <th className="px-4 py-2">When</th>
                            <th className="px-4 py-2">Monitor</th>
                            <th className="px-4 py-2">Result</th>
                            <th className="px-4 py-2">Latency</th>
                            <th className="px-4 py-2">Message</th>
                        </tr>
                    </thead>
                    <tbody>
                        {results.map((row) => (
                            <tr key={row.id} className="border-t border-nm-celadon/10">
                                <td className="px-4 py-2 font-mono text-xs">{row.checked_at}</td>
                                <td className="px-4 py-2">
                                    <Link
                                        className="text-nm-celadon-mid hover:underline"
                                        href={`/admin/monitors/${row.monitor_id}`}
                                    >
                                        {row.monitor_name}
                                    </Link>
                                </td>
                                <td className={`px-4 py-2 ${row.success ? 'status-up' : 'status-down'}`}>
                                    {row.success ? 'Up' : 'Down'}
                                </td>
                                <td className="px-4 py-2 font-mono">
                                    {row.latency_ms ?? '—'}
                                    {row.latency_ms != null ? 'ms' : ''}
                                </td>
                                <td className="px-4 py-2 text-nm-cream/70">{row.message ?? '—'}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </AdminLayout>
    );
}
