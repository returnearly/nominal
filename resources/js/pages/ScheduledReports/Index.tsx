import { Head, router } from '@inertiajs/react';

import AdminLayout from '../../layouts/AdminLayout';
import type { ScheduledReportRow } from '../../types';

export default function Index({ reports }: { reports: ScheduledReportRow[] }) {
    return (
        <AdminLayout title="Scheduled Reports">
            <Head title="Scheduled Reports" />
            <div className="nm-panel overflow-hidden rounded-xl">
                <table className="min-w-full text-left text-sm">
                    <thead className="text-xs uppercase tracking-wide text-nm-cream/45">
                        <tr>
                            <th className="px-4 py-2">Name</th>
                            <th className="px-4 py-2">Cadence</th>
                            <th className="px-4 py-2">Scope</th>
                            <th className="px-4 py-2">Next run</th>
                            <th className="px-4 py-2">Last error</th>
                            <th className="px-4 py-2" />
                        </tr>
                    </thead>
                    <tbody>
                        {reports.map((report) => (
                            <tr key={report.id} className="border-t border-nm-celadon/10">
                                <td className="px-4 py-2">{report.name}</td>
                                <td className="px-4 py-2 uppercase">{report.cadence}</td>
                                <td className="px-4 py-2 uppercase">{report.scope}</td>
                                <td className="px-4 py-2 font-mono text-xs">{report.next_run_at ?? '—'}</td>
                                <td className="px-4 py-2 text-nm-cream/70">{report.last_error ?? '—'}</td>
                                <td className="px-4 py-2 text-right">
                                    <button
                                        type="button"
                                        className="nm-btn nm-btn-ghost !py-1 !text-xs"
                                        onClick={() => router.post(`/admin/scheduled-reports/${report.id}/send`)}
                                    >
                                        Send now
                                    </button>
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </AdminLayout>
    );
}
