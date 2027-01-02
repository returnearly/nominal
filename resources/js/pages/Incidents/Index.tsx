import { Link } from '@inertiajs/react';

import { Select } from '@/components/form';
import { IncidentTable } from '@/components/incidents';
import { Pagination } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { applyFilters } from '@/lib/form';
import type { Choice, IncidentRow, Paginated } from '@/types';

type Filters = { status: string | null; status_page_id: string | null };

export default function Index({
    incidents,
    filters,
    pages,
    statuses,
}: {
    incidents: Paginated<IncidentRow>;
    filters: Filters;
    pages: Choice[];
    statuses: Choice[];
}) {
    return (
        <AdminLayout
            title="Incidents"
            actions={
                <Link href="/admin/incidents/create" className="nm-btn nm-btn-primary">
                    New incident
                </Link>
            }
        >
            <div className="flex flex-wrap gap-3">
                <div className="w-48">
                    <Select
                        ariaLabel="Status"
                        placeholder="All statuses"
                        options={statuses}
                        value={filters.status}
                        onChange={(status) => applyFilters('/admin/incidents', { ...filters, status })}
                    />
                </div>
                <div className="w-56">
                    <Select
                        ariaLabel="Status page"
                        placeholder="All status pages"
                        options={pages}
                        value={filters.status_page_id}
                        onChange={(status_page_id) => applyFilters('/admin/incidents', { ...filters, status_page_id })}
                    />
                </div>
            </div>
            <IncidentTable incidents={incidents.data} showPage />
            <Pagination page={incidents} />
        </AdminLayout>
    );
}
