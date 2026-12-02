import { Head } from '@inertiajs/react';

import AdminLayout from '../../layouts/AdminLayout';
import type { IncidentRow } from '../../types';

export default function Index({ incidents }: { incidents: IncidentRow[] }) {
    return (
        <AdminLayout title="Incidents">
            <Head title="Incidents" />
            <div className="nm-panel overflow-hidden rounded-xl">
                <table className="min-w-full text-left text-sm">
                    <thead className="text-xs uppercase tracking-wide text-nm-cream/45">
                        <tr>
                            <th className="px-4 py-2">Title</th>
                            <th className="px-4 py-2">Page</th>
                            <th className="px-4 py-2">Status</th>
                            <th className="px-4 py-2">Impact</th>
                            <th className="px-4 py-2">Started</th>
                        </tr>
                    </thead>
                    <tbody>
                        {incidents.map((incident) => (
                            <tr key={incident.id} className="border-t border-nm-celadon/10">
                                <td className="px-4 py-2">{incident.title}</td>
                                <td className="px-4 py-2">{incident.status_page_name}</td>
                                <td className="px-4 py-2 uppercase">{incident.status}</td>
                                <td className="px-4 py-2 uppercase">{incident.impact}</td>
                                <td className="px-4 py-2 font-mono text-xs">{incident.started_at}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </AdminLayout>
    );
}
