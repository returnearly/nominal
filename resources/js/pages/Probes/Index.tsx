import { Link } from '@inertiajs/react';

import { Badge, DeleteAction, Pagination, RowActions, Table, SearchBox } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { ListFilters, Paginated } from '@/types';

type Row = {
    id: string;
    name: string;
    slug: string;
    queue: string;
    enabled: boolean;
    is_default: boolean;
    monitor_count: number;
};

export default function Index({ probes, filters }: { probes: Paginated<Row>; filters: ListFilters }) {
    return (
        <AdminLayout
            title="Probes"
            actions={
                <Link href="/admin/settings/probes/create" className="nm-btn nm-btn-primary">
                    New probe
                </Link>
            }
        >
            <div className="flex">
                <SearchBox path="/admin/settings/probes" filters={filters} label="Search probes" />
            </div>
            <Table
                sorting={{ path: '/admin/settings/probes', filters, fallback: ['name', 'asc'] }}
                bulk={{
                    href: '/admin/settings/probes',
                    noun: 'probe',
                    names: Object.fromEntries(probes.data.map((probe) => [probe.id, probe.name])),
                }}
                columns={[
                    { label: 'Name', sort: 'name' },
                    { label: 'Slug', sort: 'slug' },
                    'Queue',
                    'Monitors',
                    'Status',
                    '',
                ]}
                empty="No probes yet."
            >
                {probes.data.map((probe) => (
                    <tr key={probe.id}>
                        <td>
                            <Link href={`/admin/settings/probes/${probe.id}/edit`} className="nm-link">
                                {probe.name}
                            </Link>
                        </td>
                        <td className="font-mono text-xs">{probe.slug}</td>
                        <td className="font-mono text-xs">{probe.queue}</td>
                        <td>{probe.monitor_count}</td>
                        <td>
                            <div className="flex gap-1.5">
                                <Badge color={probe.enabled ? 'success' : 'gray'}>
                                    {probe.enabled ? 'Enabled' : 'Disabled'}
                                </Badge>
                                {probe.is_default && <Badge color="info">Default</Badge>}
                            </div>
                        </td>
                        <RowActions>
                            <DeleteAction small href={`/admin/settings/probes/${probe.id}`} name={probe.name} />
                        </RowActions>
                    </tr>
                ))}
            </Table>
            <Pagination page={probes} />
        </AdminLayout>
    );
}
