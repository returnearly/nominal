import { Link } from '@inertiajs/react';

import { Action, Badge, DeleteAction, Pagination, RowActions, Table, SearchBox } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { dateTime, plural } from '@/lib/format';
import type { ListFilters, Paginated } from '@/types';

type Row = {
    id: string;
    title: string;
    message: string | null;
    starts_at: string;
    ends_at: string | null;
    applies_to_all: boolean;
    phase: string;
    editable: boolean;
    monitor_count: number;
};

const PHASES: Record<string, [string, string]> = {
    active: ['Active', 'warning'],
    scheduled: ['Scheduled', 'info'],
    ended: ['Ended', 'gray'],
    cancelled: ['Cancelled', 'gray'],
};

export default function Index({ windows, filters }: { windows: Paginated<Row>; filters: ListFilters }) {
    return (
        <AdminLayout
            title="Maintenance"
            actions={
                <Link href="/admin/maintenance/create" className="nm-btn nm-btn-primary">
                    New window
                </Link>
            }
        >
            <div className="flex">
                <SearchBox path="/admin/maintenance" filters={filters} label="Search maintenance windows" />
            </div>
            <Table
                sorting={{ path: '/admin/maintenance', filters, fallback: ['starts_at', 'desc'] }}
                columns={[
                    { label: 'Title', sort: 'title' },
                    'Phase',
                    'Monitors',
                    { label: 'Starts', sort: 'starts_at', desc: true },
                    'Ends',
                    '',
                ]}
                empty="No maintenance windows."
            >
                {windows.data.map((window) => {
                    const base = `/admin/maintenance/${window.id}`;
                    const [label, color] = PHASES[window.phase] ?? [window.phase, 'gray'];
                    return (
                        <tr key={window.id}>
                            <td>
                                {window.editable ? (
                                    <Link href={`${base}/edit`} className="nm-link">
                                        {window.title}
                                    </Link>
                                ) : (
                                    <span className="font-semibold">{window.title}</span>
                                )}
                                {window.message && (
                                    <div className="nm-muted line-clamp-1 text-xs">{window.message}</div>
                                )}
                            </td>
                            <td>
                                <Badge color={color}>{label}</Badge>
                            </td>
                            <td className="whitespace-nowrap">
                                {window.applies_to_all ? 'All monitors' : plural(window.monitor_count, 'monitor')}
                            </td>
                            <td className="whitespace-nowrap">{dateTime(window.starts_at)}</td>
                            <td className="whitespace-nowrap">
                                {window.ends_at ? dateTime(window.ends_at) : 'Until ended'}
                            </td>
                            <RowActions>
                                {window.editable && (
                                    <Action
                                        small
                                        href={`${base}/end`}
                                        label={window.phase === 'scheduled' ? 'Cancel window' : 'End now'}
                                        confirm={{
                                            title:
                                                window.phase === 'scheduled'
                                                    ? `Cancel ${window.title}?`
                                                    : `End ${window.title}?`,
                                            body: 'The window stays in the list for reference.',
                                        }}
                                    />
                                )}
                                <DeleteAction small href={base} name={window.title} />
                            </RowActions>
                        </tr>
                    );
                })}
            </Table>
            <Pagination page={windows} />
        </AdminLayout>
    );
}
