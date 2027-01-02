import { Link } from '@inertiajs/react';
import { Fragment, type PointerEvent, useState } from 'react';

import { Badge, type Column, Empty, Heading, StatusBadge } from '@/components/ui';
import { ago, dateTime, latency, uptime } from '@/lib/format';
import type { CheckRow, MonitorCard as Card, Point, RecentCheck, Sorting } from '@/types';

export function Heartbeat({ checks, tall }: { checks: RecentCheck[]; tall?: boolean }) {
    const [hover, setHover] = useState<number | null>(null);
    const bars = checks.slice(-40);
    const padding = 40 - bars.length;
    const peak = Math.max(1, ...bars.map((check) => check.latency_ms ?? 0));
    const active = hover != null ? bars[hover] : undefined;
    const at = hover != null ? ((padding + hover + 0.5) / 40) * 100 : 0;

    const track = (event: PointerEvent<HTMLDivElement>) => {
        const box = event.currentTarget.getBoundingClientRect();
        const index = Math.floor(((event.clientX - box.left) / box.width) * 40) - padding;
        setHover(index >= 0 && index < bars.length ? index : null);
    };

    return (
        <div
            className={`relative flex items-end gap-0.5 ${tall ? 'h-12' : 'h-8'}`}
            role="img"
            aria-label="Recent checks"
            onPointerMove={track}
            onPointerDown={track}
            onPointerLeave={() => setHover(null)}
        >
            {Array.from({ length: padding }, (_, index) => (
                <span key={`empty-${index}`} className="h-1/4 flex-1 rounded-xs bg-white/8" />
            ))}
            {bars.map((check, index) => (
                <span
                    key={index}
                    className={`flex-1 rounded-xs ${check.success ? 'bg-nm-celadon/75' : 'bg-nm-down'} ${index === hover ? 'ring-1 ring-white/70' : ''}`}
                    style={{
                        height: `${check.success && check.latency_ms != null ? 25 + (check.latency_ms / peak) * 75 : 100}%`,
                    }}
                />
            ))}
            {active && (
                <div
                    role="tooltip"
                    className="pointer-events-none absolute bottom-full z-30 mb-2 flex w-64 max-w-[80vw] flex-col gap-1 rounded-lg border border-nm-celadon/30 bg-nm-void px-3 py-2 text-xs shadow-xl"
                    style={{ left: `${at}%`, transform: `translateX(-${at}%)` }}
                >
                    <div className="flex justify-between gap-3">
                        <span className={`font-medium ${active.success ? 'text-nm-celadon' : 'text-[#ff8f8c]'}`}>
                            {active.success ? 'Passed' : 'Failed'}
                        </span>
                        <span className="font-mono">{latency(active.latency_ms)}</span>
                    </div>
                    <span className="nm-muted">{dateTime(active.checked_at, true)}</span>
                    {active.probe && <span className="nm-muted">Probe: {active.probe}</span>}
                    {active.message && <span className="break-words">{active.message}</span>}
                </div>
            )}
        </div>
    );
}

export function Tags({ tags }: { tags: string[] }) {
    if (tags.length === 0) {
        return null;
    }
    return (
        <div className="flex flex-wrap gap-1.5">
            {tags.map((tag) => (
                <span
                    key={tag}
                    className="rounded-md border border-nm-celadon/15 px-1.5 py-0.5 text-xs text-nm-cream/70"
                >
                    {tag}
                </span>
            ))}
        </div>
    );
}

export function MonitorCard({ monitor }: { monitor: Card }) {
    const latest = monitor.recent.at(-1);

    return (
        <Link
            href={`/admin/monitors/${monitor.id}`}
            className={`nm-panel flex min-w-0 flex-col gap-4 p-4 transition hover:border-nm-celadon/40 hover:bg-nm-forest ${
                monitor.status === 'down' ? 'border-nm-down/50' : ''
            }`}
        >
            <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                    <div className="truncate font-semibold">{monitor.name}</div>
                    <div className="nm-muted mt-0.5 truncate font-mono text-xs">{monitor.target}</div>
                </div>
                {monitor.enabled ? <StatusBadge status={monitor.status} /> : <Badge>Disabled</Badge>}
            </div>
            <Heartbeat checks={monitor.recent} />
            <dl className="grid grid-cols-3 gap-3 text-sm">
                <div>
                    <dt className="nm-muted text-xs">Latency</dt>
                    <dd className="font-mono">{latency(latest?.latency_ms)}</dd>
                </div>
                <div>
                    <dt className="nm-muted text-xs">24h uptime</dt>
                    <dd className="font-mono">{uptime(monitor.uptime.twenty_four_hours)}</dd>
                </div>
                <div className="text-right">
                    <dt className="nm-muted text-xs">{monitor.type_label}</dt>
                    <dd className="truncate">{ago(monitor.last_checked_at, 'Not checked')}</dd>
                </div>
            </dl>
            <Tags tags={monitor.tags} />
        </Link>
    );
}

export function LatencyChart({ points }: { points: Point[] }) {
    const [hover, setHover] = useState<number | null>(null);
    const measured = points.filter((point): point is Point & { latency_ms: number } => point.latency_ms != null);

    if (measured.length < 2) {
        return <Empty>The latency chart appears after a few checks.</Empty>;
    }

    const values = measured.map((point) => point.latency_ms);
    const max = Math.max(...values);
    const min = Math.min(...values);
    const average = Math.round(values.reduce((sum, value) => sum + value, 0) / values.length);
    const top = Math.max(10, max * 1.1);
    const times = measured.map((point) => new Date(point.checked_at).getTime());
    const span = Math.max(1, times[times.length - 1] - times[0]);
    const x = (index: number) => ((times[index] - times[0]) / span) * 100;
    const y = (value: number) => 100 - (value / top) * 100;
    const line = measured.map((point, index) => `${x(index)},${y(point.latency_ms)}`).join(' ');
    const active = hover != null ? measured[hover] : undefined;

    return (
        <div className="flex flex-col gap-3">
            <div className="flex flex-wrap gap-x-6 gap-y-1 text-sm">
                {active ? (
                    <span>
                        <span className="font-mono">{latency(active.latency_ms)}</span>{' '}
                        <span className="nm-muted">{dateTime(active.checked_at, true)}</span>
                    </span>
                ) : (
                    (
                        [
                            ['Average', average],
                            ['Min', min],
                            ['Max', max],
                        ] as const
                    ).map(([label, value]) => (
                        <span key={label}>
                            <span className="nm-muted">{label}</span>{' '}
                            <span className="font-mono">{latency(value)}</span>
                        </span>
                    ))
                )}
            </div>
            <div
                className="relative h-44 border-b border-nm-celadon/15"
                onMouseLeave={() => setHover(null)}
                onMouseMove={(event) => {
                    const box = event.currentTarget.getBoundingClientRect();
                    const at = ((event.clientX - box.left) / box.width) * 100;
                    let nearest = 0;
                    measured.forEach((_, index) => {
                        if (Math.abs(x(index) - at) < Math.abs(x(nearest) - at)) {
                            nearest = index;
                        }
                    });
                    setHover(nearest);
                }}
            >
                <svg
                    viewBox="0 0 100 100"
                    preserveAspectRatio="none"
                    className="size-full overflow-visible"
                    role="img"
                    aria-label={`Latency chart, average ${latency(average)}`}
                >
                    <polygon points={`0,100 ${line} 100,100`} className="fill-nm-celadon/10" />
                    <polyline
                        points={line}
                        fill="none"
                        className="stroke-nm-celadon"
                        strokeWidth="2"
                        vectorEffect="non-scaling-stroke"
                    />
                    {active && hover != null && (
                        <line
                            x1={x(hover)}
                            x2={x(hover)}
                            y1="0"
                            y2="100"
                            className="stroke-white/30"
                            vectorEffect="non-scaling-stroke"
                        />
                    )}
                </svg>
                {measured.map(
                    (point, index) =>
                        (!point.success || index === hover) && (
                            <span
                                key={index}
                                className={`pointer-events-none absolute size-2 -translate-1/2 rounded-full ${point.success ? 'bg-nm-celadon' : 'bg-nm-down'}`}
                                style={{ left: `${x(index)}%`, top: `${y(point.latency_ms)}%` }}
                            />
                        ),
                )}
            </div>
            <div className="nm-muted flex justify-between text-xs">
                <span>{dateTime(measured[0].checked_at)}</span>
                <span>{dateTime(measured[measured.length - 1].checked_at)}</span>
            </div>
        </div>
    );
}

export function CheckTable({
    checks,
    showMonitor,
    sorting,
}: {
    checks: CheckRow[];
    showMonitor?: boolean;
    sorting?: Sorting;
}) {
    const [open, setOpen] = useState<string | null>(null);
    const columns: Column[] = [
        'Result',
        ...(showMonitor ? [{ label: 'Monitor', sort: 'monitor' }] : []),
        { label: 'Latency', sort: 'latency_ms', desc: true },
        'HTTP',
        'Probe',
        'Message',
        { label: 'Checked', sort: 'checked_at', desc: true },
    ];

    return (
        <div className="nm-panel overflow-x-auto">
            {checks.length === 0 ? (
                <Empty>No checks found.</Empty>
            ) : (
                <table className="nm-table">
                    <thead>
                        <tr>
                            {columns.map((column, index) => (
                                <Heading key={index} column={column} sorting={sorting} />
                            ))}
                        </tr>
                    </thead>
                    <tbody>
                        {checks.map((check) => {
                            const expanded = open === check.id;
                            return (
                                <Fragment key={check.id}>
                                    <tr
                                        className="cursor-pointer hover:bg-nm-celadon/5"
                                        onClick={() => setOpen(expanded ? null : check.id)}
                                    >
                                        <td>
                                            <button type="button" aria-expanded={expanded} aria-label="Check details">
                                                <Badge color={check.success ? 'success' : 'danger'}>
                                                    {check.success ? 'Passed' : 'Failed'}
                                                </Badge>
                                            </button>
                                        </td>
                                        {showMonitor && (
                                            <td>
                                                {check.monitor_deleted ? (
                                                    <span className="nm-muted">{check.monitor_name} (deleted)</span>
                                                ) : (
                                                    <Link
                                                        href={`/admin/monitors/${check.monitor_id}`}
                                                        className="nm-link"
                                                        onClick={(event) => event.stopPropagation()}
                                                    >
                                                        {check.monitor_name}
                                                    </Link>
                                                )}
                                            </td>
                                        )}
                                        <td className="font-mono whitespace-nowrap">{latency(check.latency_ms)}</td>
                                        <td className="font-mono">{check.http_status ?? '—'}</td>
                                        <td className="whitespace-nowrap">{check.probe ?? '—'}</td>
                                        <td className="nm-muted w-full max-w-0 truncate">{check.message ?? '—'}</td>
                                        <td className="nm-muted whitespace-nowrap">
                                            {dateTime(check.checked_at, true)}
                                        </td>
                                    </tr>
                                    {expanded && (
                                        <tr className="bg-black/30">
                                            <td colSpan={columns.length}>
                                                <div className="flex flex-col gap-2 py-1">
                                                    {check.message && <p className="break-words">{check.message}</p>}
                                                    {check.resolved_ip && (
                                                        <p className="nm-muted">
                                                            Resolved IP:{' '}
                                                            <span className="font-mono">{check.resolved_ip}</span>
                                                        </p>
                                                    )}
                                                    {check.conditions.map((condition, index) => (
                                                        <div
                                                            key={index}
                                                            className="flex flex-wrap gap-3 font-mono text-xs"
                                                        >
                                                            <span
                                                                className={
                                                                    condition.passed
                                                                        ? 'text-nm-celadon'
                                                                        : 'text-[#ff8f8c]'
                                                                }
                                                            >
                                                                {condition.passed ? '✓' : '✗'}
                                                            </span>
                                                            <span>{condition.expression}</span>
                                                            <span className="nm-muted line-clamp-3 break-all">
                                                                actual:{' '}
                                                                {typeof condition.actual === 'string'
                                                                    ? condition.actual
                                                                    : JSON.stringify(condition.actual)}
                                                            </span>
                                                        </div>
                                                    ))}
                                                    {!check.message &&
                                                        !check.resolved_ip &&
                                                        !check.conditions.length && (
                                                            <p className="nm-muted">No further details.</p>
                                                        )}
                                                </div>
                                            </td>
                                        </tr>
                                    )}
                                </Fragment>
                            );
                        })}
                    </tbody>
                </table>
            )}
        </div>
    );
}
