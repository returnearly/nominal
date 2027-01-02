import { Link } from '@inertiajs/react';

import { Action, Badge, DeleteAction, Pagination, RowActions, Table, Time, SearchBox } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { ListFilters, Paginated } from '@/types';

type Row = {
    id: string;
    name: string;
    enabled: boolean;
    cadence: string;
    schedule: string;
    scope: string;
    recipients: string[];
    next_run_at: string | null;
    last_sent_at: string | null;
    last_error: string | null;
};

export default function Index({ reports, filters }: { reports: Paginated<Row>; filters: ListFilters }) {
    return (
        <AdminLayout
            title="Scheduled reports"
            actions={
                <Link href="/admin/scheduled-reports/create" className="nm-btn nm-btn-primary">
                    New report
                </Link>
            }
        >
            <div className="flex">
                <SearchBox path="/admin/scheduled-reports" filters={filters} label="Search reports" />
            </div>
            <Table
                sorting={{ path: '/admin/scheduled-reports', filters, fallback: ['name', 'asc'] }}
                columns={[
                    { label: 'Name', sort: 'name' },
                    'Schedule',
                    'Scope',
                    'To',
                    { label: 'Next', sort: 'next_run_at' },
                    'Last sent',
                    '',
                ]}
                empty="No scheduled reports."
            >
                {reports.data.map((report) => (
                    <tr key={report.id}>
                        <td>
                            <Link href={`/admin/scheduled-reports/${report.id}/edit`} className="nm-link">
                                {report.name}
                            </Link>
                            {report.last_error && (
                                <div className="nm-error line-clamp-2 max-w-xs" title={report.last_error}>
                                    {report.last_error}
                                </div>
                            )}
                        </td>
                        <td>{report.schedule}</td>
                        <td>{report.scope}</td>
                        <td>{report.recipients.join(', ')}</td>
                        <td>
                            {report.enabled ? <Time value={report.next_run_at} fallback="—" /> : <Badge>Off</Badge>}
                        </td>
                        <td>
                            <Time value={report.last_sent_at} />
                        </td>
                        <RowActions>
                            <Action
                                small
                                href={`/admin/scheduled-reports/${report.id}/send`}
                                label="Send now"
                                confirm={{
                                    title: `Send ${report.name} now?`,
                                    body: `This emails ${report.recipients.join(', ')} and keeps the regular schedule.`,
                                }}
                            />
                            <DeleteAction small href={`/admin/scheduled-reports/${report.id}`} name={report.name} />
                        </RowActions>
                    </tr>
                ))}
            </Table>
            <Pagination page={reports} />
        </AdminLayout>
    );
}
