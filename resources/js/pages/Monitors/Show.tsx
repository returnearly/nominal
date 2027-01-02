import { Link, usePage } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import { DateTimeInput, Input, Textarea } from '@/components/form';
import { CheckTable, Heartbeat, LatencyChart, Tags } from '@/components/monitors';
import {
    Action,
    Badge,
    CopyButton,
    CopyField,
    DeleteAction,
    Modal,
    Notice,
    Pagination,
    Panel,
    StatusBadge,
    Time,
} from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import { date, dateTime, duration, offline, uptime } from '@/lib/format';
import type { ListFilters, CheckRow, Choice, MonitorCard, Paginated, Point, Uptime } from '@/types';

type Detail = MonitorCard & {
    method: string | null;
    timeout_seconds: number;
    retention_days: number;
    follow_redirects: boolean;
    verify_tls: boolean;
    starttls: string | null;
    heartbeat_grace_seconds: number;
    dns_query: string | null;
    next_check_at: string | null;
    last_status_changed_at: string | null;
    last_heartbeat_at: string | null;
    certificate_expires_at: string | null;
    domain_expires_at: string | null;
    conditions: string[];
    probes: string[];
    channels: string[];
    heartbeat_urls: Choice[];
    badge_markdown: string;
    maintenance: { id: string; title: string; message: string | null; ends_at: string | null } | null;
    direct_maintenance: boolean;
};

const WINDOWS: [keyof Uptime, string, number][] = [
    ['one_hour', '1 hour', 1],
    ['twenty_four_hours', '24 hours', 24],
    ['seven_days', '7 days', 7 * 24],
    ['thirty_days', '30 days', 30 * 24],
    ['ninety_days', '90 days', 90 * 24],
];

function StartMaintenance({ base }: { base: string }) {
    const [open, setOpen] = useState(false);
    const form = useResourceForm(`${base}/maintenance`, null, {
        title: 'Maintenance',
        message: '',
        ends_at: null as string | null,
    });

    return (
        <>
            <button type="button" className="nm-btn nm-btn-ghost" onClick={() => setOpen(true)}>
                Start maintenance
            </button>
            <Modal open={open} title="Start maintenance" onClose={() => setOpen(false)}>
                <form onSubmit={form.submit} className="flex flex-col gap-4">
                    <Input label="Title" required {...form.bind('title')} />
                    <Textarea label="Message" {...form.bind('message')} />
                    <DateTimeInput
                        label="Ends at"
                        hint="Leave empty to keep maintenance on until you end it."
                        {...form.bind('ends_at')}
                    />
                    <div className="flex justify-end gap-2">
                        <button type="button" className="nm-btn nm-btn-ghost" onClick={() => setOpen(false)}>
                            Cancel
                        </button>
                        <button type="submit" className="nm-btn nm-btn-primary" disabled={form.processing}>
                            Start
                        </button>
                    </div>
                </form>
            </Modal>
        </>
    );
}

export default function Show({
    monitor,
    history,
    trend,
    hourly,
    filters,
}: {
    monitor: Detail;
    history: Paginated<CheckRow>;
    trend: Point[];
    hourly: boolean;
    filters: ListFilters;
}) {
    const { apiManaged } = usePage().props.nominal;
    const base = `/admin/monitors/${monitor.id}`;
    const heartbeat = monitor.type === 'heartbeat';
    const http = monitor.type === 'http' || monitor.type === 'graphql';

    const facts: [string, ReactNode][] = [
        ['Type', monitor.type_label],
        ['Interval', `Every ${duration(monitor.interval_seconds)}`],
        ['Last checked', <Time key="c" value={monitor.last_checked_at} />],
        ['Next check', <Time key="n" value={monitor.next_check_at} fallback="—" />],
        ['Status changed', <Time key="s" value={monitor.last_status_changed_at} fallback="—" />],
    ];
    if (heartbeat) {
        facts.push(['Last heartbeat', <Time key="h" value={monitor.last_heartbeat_at} />]);
        if (monitor.heartbeat_grace_seconds > 0) {
            facts.push(['Grace period', duration(monitor.heartbeat_grace_seconds)]);
        }
    } else {
        facts.push(['Timeout', duration(monitor.timeout_seconds)]);
        facts.push(['Probes', monitor.probes.join(', ') || 'None']);
    }
    if (http) {
        facts.push(['Method', monitor.method ?? 'GET']);
        facts.push(['Follow redirects', monitor.follow_redirects ? 'Yes' : 'No']);
    }
    if (monitor.starttls) {
        facts.push(['STARTTLS', monitor.starttls]);
    }
    if (monitor.dns_query) {
        facts.push(['DNS query', monitor.dns_query]);
    }
    if (monitor.certificate_expires_at) {
        facts.push(['Certificate expires', date(monitor.certificate_expires_at)]);
    }
    if (monitor.domain_expires_at) {
        facts.push(['Domain expires', date(monitor.domain_expires_at)]);
    }
    facts.push(['Alerts', monitor.channels.join(', ') || 'None']);
    facts.push(['Retention', `${monitor.retention_days} days`]);

    return (
        <AdminLayout
            title={monitor.name}
            back={{ href: '/admin/monitors', label: 'Monitors' }}
            subtitle={
                <div className="flex flex-wrap items-center gap-3">
                    <StatusBadge status={monitor.status} />
                    {!monitor.enabled && <Badge>Disabled</Badge>}
                    <span className="font-mono text-xs break-all">{monitor.target}</span>
                    <Tags tags={monitor.tags} />
                </div>
            }
            actions={
                <>
                    {!heartbeat && !monitor.paused && (
                        <Action href={`${base}/check`} label="Check now" variant="primary" />
                    )}
                    {monitor.paused ? (
                        <Action href={`${base}/resume`} label="Resume" />
                    ) : (
                        <Action href={`${base}/pause`} label="Pause" />
                    )}
                    {monitor.direct_maintenance ? (
                        <Action
                            href={`${base}/maintenance`}
                            method="delete"
                            label="End maintenance"
                            confirm={{ title: 'End maintenance?', body: 'Alerts for this monitor resume.' }}
                        />
                    ) : (
                        !monitor.maintenance && <StartMaintenance base={base} />
                    )}
                    <Link href={`${base}/edit`} className="nm-btn nm-btn-ghost">
                        {apiManaged ? 'Settings' : 'Edit'}
                    </Link>
                </>
            }
        >
            {monitor.maintenance && (
                <Notice tone="warning">
                    <Link href={`/admin/maintenance/${monitor.maintenance.id}/edit`} className="nm-link">
                        {monitor.maintenance.title}
                    </Link>{' '}
                    <span className="nm-muted">
                        {monitor.maintenance.ends_at ? `until ${dateTime(monitor.maintenance.ends_at)}` : 'until ended'}
                    </span>
                    {monitor.maintenance.message && <p className="mt-1">{monitor.maintenance.message}</p>}
                </Notice>
            )}
            {monitor.description && <p className="max-w-3xl text-sm whitespace-pre-line">{monitor.description}</p>}

            <dl className="grid grid-cols-2 gap-3 sm:grid-cols-5">
                {WINDOWS.map(([key, label, hours]) => {
                    const value = monitor.uptime[key];
                    return (
                        <div key={key} className="nm-panel px-4 py-3">
                            <dt className="nm-muted text-sm">{label}</dt>
                            <dd className="mt-1 font-mono text-xl">{uptime(value)}</dd>
                            {value != null && (
                                <dd className="nm-muted mt-0.5 font-mono text-xs">[{offline(value, hours)}] offline</dd>
                            )}
                        </div>
                    );
                })}
            </dl>

            <div className="grid items-start gap-6 lg:grid-cols-3">
                <div className="flex min-w-0 flex-col gap-6 lg:col-span-2">
                    <Panel
                        title="Latency"
                        description={hourly ? 'Hourly average over the last 24 hours' : 'Recent checks'}
                    >
                        <div className="flex flex-col gap-5">
                            <LatencyChart points={trend} />
                            <Heartbeat checks={monitor.recent} />
                        </div>
                    </Panel>
                    {monitor.heartbeat_urls.length > 0 && (
                        <Panel title="Heartbeat URLs" description="Call these from your job.">
                            <div className="flex flex-col gap-4">
                                {monitor.heartbeat_urls.map((url) => (
                                    <CopyField key={url.label} label={url.label} value={url.value} />
                                ))}
                            </div>
                        </Panel>
                    )}
                    <div className="flex flex-col gap-3">
                        <h2 className="font-semibold">Check history</h2>
                        <CheckTable
                            checks={history.data}
                            sorting={{ path: base, filters, fallback: ['checked_at', 'desc'] }}
                        />
                        <Pagination page={history} />
                    </div>
                </div>

                <div className="flex min-w-0 flex-col gap-6">
                    <Panel title="Details">
                        <dl className="flex flex-col gap-2.5 text-sm">
                            {facts.map(([label, value]) => (
                                <div key={label} className="flex justify-between gap-4">
                                    <dt className="nm-muted">{label}</dt>
                                    <dd className="text-right break-words">{value}</dd>
                                </div>
                            ))}
                        </dl>
                    </Panel>
                    {monitor.conditions.length > 0 && (
                        <Panel title="Conditions">
                            <ul className="flex flex-col gap-2 font-mono text-xs break-all">
                                {monitor.conditions.map((condition, index) => (
                                    <li key={index}>{condition}</li>
                                ))}
                            </ul>
                        </Panel>
                    )}
                    <Panel
                        title="More"
                        actions={<CopyButton value={monitor.badge_markdown} label="Copy badge Markdown" />}
                    >
                        <div className="flex flex-wrap gap-2">
                            {!apiManaged && (
                                <Link
                                    href={`/admin/monitors/create?replicate=${monitor.id}`}
                                    className="nm-btn nm-btn-ghost nm-btn-sm"
                                >
                                    Duplicate
                                </Link>
                            )}
                            <Action
                                small
                                variant="danger"
                                href={`${base}/clear-statistics`}
                                label="Clear statistics"
                                confirm={{
                                    title: 'Clear statistics?',
                                    body: "This permanently deletes this monitor's check history and resets its uptime. The monitor and its settings stay.",
                                }}
                            />
                            {!apiManaged && <DeleteAction small href={base} name={monitor.name} />}
                        </div>
                    </Panel>
                </div>
            </div>
        </AdminLayout>
    );
}
