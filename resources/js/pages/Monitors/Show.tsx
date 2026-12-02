import { Head, Link, router, usePoll } from '@inertiajs/react';

import Heartbeat from '../../components/Heartbeat';
import StatusBadge from '../../components/StatusBadge';
import AdminLayout from '../../layouts/AdminLayout';
import type { CheckResultRow, MonitorCard, MonitorStatus } from '../../types';

type TrendPoint = { checked_at: string; latency_ms: number | null; success: boolean };

type Props = {
    monitor: MonitorCard & {
        method: string | null;
        interval_seconds: number;
        timeout_seconds: number;
        follow_redirects: boolean;
        verify_tls: boolean;
        conditions: string[];
        request_body: string | null;
    };
    history: CheckResultRow[];
    trend: TrendPoint[];
    apiManaged: boolean;
};

function formatMs(ms: number | null): string {
    if (ms == null) return '—';
    return ms < 1000 ? `${ms}ms` : `${(ms / 1000).toFixed(2)}s`;
}

function TrendChart({ points }: { points: TrendPoint[] }) {
    const values = points.map((p) => p.latency_ms ?? 0);
    const max = Math.max(1, ...values);
    const width = 640;
    const height = 160;
    const path = points
        .map((point, index) => {
            const x = points.length <= 1 ? 0 : (index / (points.length - 1)) * width;
            const y = height - ((point.latency_ms ?? 0) / max) * (height - 8) - 4;
            return `${index === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`;
        })
        .join(' ');

    return (
        <svg viewBox={`0 0 ${width} ${height}`} className="h-40 w-full">
            <path d={path} fill="none" stroke="#5ADEB7" strokeWidth="2.5" />
        </svg>
    );
}

export default function Show({ monitor, history, trend, apiManaged }: Props) {
    usePoll(10_000, { only: ['monitor', 'history', 'trend'] });

    function runCheck() {
        router.post(`/admin/monitors/${monitor.id}/check`);
    }

    function togglePause() {
        const action = monitor.status === 'paused' ? 'resume' : 'pause';
        router.post(`/admin/monitors/${monitor.id}/${action}`);
    }

    return (
        <AdminLayout title={monitor.name}>
            <Head title={monitor.name} />

            <div className="mb-6 flex flex-wrap items-center gap-3">
                <StatusBadge status={monitor.status as MonitorStatus} />
                <span className="font-mono text-sm text-nm-cream/55 break-all">{monitor.target}</span>
                <div className="ml-auto flex flex-wrap gap-2">
                    <button type="button" className="nm-btn nm-btn-ghost" onClick={runCheck}>
                        Check now
                    </button>
                    <button type="button" className="nm-btn nm-btn-ghost" onClick={togglePause}>
                        {monitor.status === 'paused' ? 'Resume' : 'Pause'}
                    </button>
                    {!apiManaged && (
                        <Link href={`/admin/monitors/${monitor.id}/edit`} className="nm-btn nm-btn-primary">
                            Edit
                        </Link>
                    )}
                </div>
            </div>

            <div className="grid gap-4 lg:grid-cols-3">
                <div className="nm-panel rounded-xl p-4 lg:col-span-2">
                    <div className="mb-2 text-sm text-nm-cream/55">Latency trend</div>
                    <TrendChart points={trend} />
                    <div className="mt-4">
                        <Heartbeat checks={monitor.recent} />
                    </div>
                </div>
                <div className="nm-panel space-y-3 rounded-xl p-4 text-sm">
                    <div>
                        <div className="text-xs uppercase tracking-wide text-nm-cream/45">24h uptime</div>
                        <div className="text-2xl font-semibold">
                            {monitor.uptime.twenty_four_hours == null
                                ? '—'
                                : `${monitor.uptime.twenty_four_hours.toFixed(2)}%`}
                        </div>
                    </div>
                    <div>
                        <div className="text-xs uppercase tracking-wide text-nm-cream/45">Interval</div>
                        <div>
                            {monitor.interval_seconds}s / timeout {monitor.timeout_seconds}s
                        </div>
                    </div>
                    <div>
                        <div className="text-xs uppercase tracking-wide text-nm-cream/45">Type</div>
                        <div className="uppercase">{monitor.type}</div>
                    </div>
                    {monitor.conditions.length > 0 && (
                        <div>
                            <div className="text-xs uppercase tracking-wide text-nm-cream/45">Conditions</div>
                            <ul className="mt-1 space-y-1 font-mono text-xs text-nm-cream/75">
                                {monitor.conditions.map((condition) => (
                                    <li key={condition}>{condition}</li>
                                ))}
                            </ul>
                        </div>
                    )}
                </div>
            </div>

            <div className="nm-panel mt-6 overflow-hidden rounded-xl">
                <div className="border-b border-nm-celadon/10 px-4 py-3 text-sm font-medium">Recent checks</div>
                <div className="overflow-x-auto">
                    <table className="min-w-full text-left text-sm">
                        <thead className="text-xs uppercase tracking-wide text-nm-cream/45">
                            <tr>
                                <th className="px-4 py-2">When</th>
                                <th className="px-4 py-2">Result</th>
                                <th className="px-4 py-2">Latency</th>
                                <th className="px-4 py-2">Status</th>
                                <th className="px-4 py-2">Message</th>
                            </tr>
                        </thead>
                        <tbody>
                            {history.map((row) => (
                                <tr key={row.id} className="border-t border-nm-celadon/10">
                                    <td className="px-4 py-2 font-mono text-xs">{row.checked_at}</td>
                                    <td className={`px-4 py-2 ${row.success ? 'status-up' : 'status-down'}`}>
                                        {row.success ? 'Up' : 'Down'}
                                    </td>
                                    <td className="px-4 py-2 font-mono">{formatMs(row.latency_ms)}</td>
                                    <td className="px-4 py-2 font-mono">{row.http_status ?? '—'}</td>
                                    <td className="px-4 py-2 text-nm-cream/70">{row.message ?? '—'}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            </div>
        </AdminLayout>
    );
}
