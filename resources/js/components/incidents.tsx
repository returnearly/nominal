import { Link } from '@inertiajs/react';

import { Badge, DeleteAction, RowActions, Table, Time } from '@/components/ui';
import type { IncidentRow, Sorting } from '@/types';

export function IncidentTable({
    incidents,
    showPage,
    sorting,
}: {
    incidents: IncidentRow[];
    showPage?: boolean;
    sorting?: Sorting;
}) {
    return (
        <Table
            columns={[
                { label: 'Incident', sort: 'title' },
                ...(showPage ? ['Status page'] : []),
                'Status',
                'Impact',
                { label: 'Started', sort: 'started_at', desc: true },
                'Resolved',
                '',
            ]}
            sorting={sorting}
            bulk={
                sorting && {
                    href: '/admin/incidents',
                    noun: 'incident',
                    names: Object.fromEntries(incidents.map((incident) => [incident.id, incident.title])),
                }
            }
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
