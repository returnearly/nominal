import { Head, router } from '@inertiajs/react';

import AdminLayout from '../../layouts/AdminLayout';
import type { MaintenanceRow } from '../../types';

export default function Index({ windows }: { windows: MaintenanceRow[] }) {
    return (
        <AdminLayout title="Maintenance">
            <Head title="Maintenance" />
            <div className="nm-panel overflow-hidden rounded-xl">
                <table className="min-w-full text-left text-sm">
                    <thead className="text-xs uppercase tracking-wide text-nm-cream/45">
                        <tr>
                            <th className="px-4 py-2">Title</th>
                            <th className="px-4 py-2">Phase</th>
                            <th className="px-4 py-2">Starts</th>
                            <th className="px-4 py-2">Ends</th>
                            <th className="px-4 py-2">Monitors</th>
                            <th className="px-4 py-2" />
                        </tr>
                    </thead>
                    <tbody>
                        {windows.map((windowRow) => (
                            <tr key={windowRow.id} className="border-t border-nm-celadon/10">
                                <td className="px-4 py-2">{windowRow.title}</td>
                                <td className="px-4 py-2 uppercase">{windowRow.phase}</td>
                                <td className="px-4 py-2 font-mono text-xs">{windowRow.starts_at}</td>
                                <td className="px-4 py-2 font-mono text-xs">{windowRow.ends_at}</td>
                                <td className="px-4 py-2">
                                    {windowRow.applies_to_all ? 'All' : windowRow.monitor_count}
                                </td>
                                <td className="px-4 py-2 text-right">
                                    {(windowRow.phase === 'active' || windowRow.phase === 'scheduled') && (
                                        <button
                                            type="button"
                                            className="nm-btn nm-btn-ghost !py-1 !text-xs"
                                            onClick={() => router.post(`/admin/maintenance/${windowRow.id}/end`)}
                                        >
                                            End
                                        </button>
                                    )}
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </AdminLayout>
    );
}
