import { Select } from '@/components/form';
import { CheckTable } from '@/components/monitors';
import { Pagination } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { applyFilters } from '@/lib/form';
import type { CheckRow, Choice, Paginated } from '@/types';

type Filters = { success: string | null; monitor_id: string | null };

export default function Index({
    results,
    filters,
    monitors,
}: {
    results: Paginated<CheckRow>;
    filters: Filters;
    monitors: Choice[];
}) {
    return (
        <AdminLayout title="History">
            <div className="flex flex-wrap gap-3">
                <div className="w-64">
                    <Select
                        ariaLabel="Monitor"
                        placeholder="All monitors"
                        options={monitors}
                        value={filters.monitor_id}
                        onChange={(monitor_id) => applyFilters('/admin/history', { ...filters, monitor_id })}
                    />
                </div>
                <div className="w-44">
                    <Select
                        ariaLabel="Result"
                        placeholder="All results"
                        options={[
                            { value: '1', label: 'Passed' },
                            { value: '0', label: 'Failed' },
                        ]}
                        value={filters.success}
                        onChange={(success) => applyFilters('/admin/history', { ...filters, success })}
                    />
                </div>
            </div>
            <CheckTable checks={results.data} showMonitor />
            <Pagination page={results} />
        </AdminLayout>
    );
}
