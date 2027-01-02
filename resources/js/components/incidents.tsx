import { Link } from '@inertiajs/react';

import { Badge, DeleteAction, RowActions, Table, Time } from '@/components/ui';
import type { IncidentRow } from '@/types';

export function IncidentTable({ incidents, showPage }: { incidents: IncidentRow[]; showPage?: boolean }) {
    return (
        <Table
            columns={['Incident', ...(showPage ? ['Status page'] : []), 'Status', 'Impact', 'Started', 'Resolved', '']}
            empty="No incidents."
        >
            {incidents.map((incident) => (
                <tr key={incident.id}>
                    <td>
                        <Link href={`/admin/incidents/${incident.id}/edit`} className="nm-link">
                            {incident.title}
                        </Link>
                    </td>
                    {showPage && <td>{incident.status_page_name}</td>}
                    <td>
                        <Badge color={incident.status_color}>{incident.status_label}</Badge>
                    </td>
                    <td>
                        <Badge color={incident.impact_color}>{incident.impact_label}</Badge>
                    </td>
                    <td>
                        <Time value={incident.started_at} />
                    </td>
                    <td>
                        <Time value={incident.resolved_at} fallback="—" />
                    </td>
                    <RowActions>
                        <DeleteAction small href={`/admin/incidents/${incident.id}`} name={incident.title} />
                    </RowActions>
                </tr>
            ))}
        </Table>
    );
}
