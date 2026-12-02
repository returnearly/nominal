import { Link } from '@inertiajs/react';

import type { MonitorCard as MonitorCardData } from '../types';
import Heartbeat from './Heartbeat';
import StatusBadge from './StatusBadge';

function formatUptime(value: number | null): string {
    if (value == null) {
        return '—';
    }
    return `${value.toFixed(2)}%`;
}

function formatLatency(ms: number | null): string {
    if (ms == null) {
        return '—';
    }
    if (ms < 1000) {
        return `${ms}ms`;
    }
    return `${(ms / 1000).toFixed(2)}s`;
}

export default function MonitorCard({ monitor }: { monitor: MonitorCardData }) {
    const latest = monitor.recent.at(-1) ?? null;

    return (
        <Link
            href={`/admin/monitors/${monitor.id}`}
            className="nm-panel block rounded-xl p-4 transition hover:border-nm-celadon/40 hover:bg-nm-forest"
        >
            <div className="mb-3 flex items-start justify-between gap-3">
                <div>
                    <div className="text-lg font-semibold tracking-tight">{monitor.name}</div>
                    <div className="mt-1 font-mono text-xs text-nm-cream/55 break-all">{monitor.target}</div>
                </div>
                <StatusBadge status={monitor.status} />
            </div>

            <Heartbeat checks={monitor.recent} />

            <div className="mt-4 grid grid-cols-3 gap-3 text-sm">
                <div>
                    <div className="text-xs uppercase tracking-wide text-nm-cream/45">Latency</div>
                    <div className="font-mono">{formatLatency(latest?.latency_ms ?? null)}</div>
                </div>
                <div>
                    <div className="text-xs uppercase tracking-wide text-nm-cream/45">24h</div>
                    <div className="font-mono">{formatUptime(monitor.uptime.twenty_four_hours)}</div>
                </div>
                <div>
                    <div className="text-xs uppercase tracking-wide text-nm-cream/45">Type</div>
                    <div className="uppercase tracking-wide">{monitor.type}</div>
                </div>
            </div>

            {monitor.tags.length > 0 && (
                <div className="mt-3 flex flex-wrap gap-1.5">
                    {monitor.tags.map((tag) => (
                        <span
                            key={tag}
                            className="rounded-full bg-nm-celadon/10 px-2 py-0.5 text-xs text-nm-celadon-mid"
                        >
                            {tag}
                        </span>
                    ))}
                </div>
            )}
        </Link>
    );
}
