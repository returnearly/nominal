import { Link } from '@inertiajs/react';

import { Badge, DeleteAction, Pagination, RowActions, Table, Time, SearchBox } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { ListFilters, Paginated } from '@/types';

type Row = {
    id: string;
    name: string;
    slug: string;
    path: string;
    published: boolean;
    protected: boolean;
    custom_domain: string | null;
    monitor_count: number;
    updated_at: string;
};

export default function Index({ pages, filters }: { pages: Paginated<Row>; filters: ListFilters }) {
    return (
        <AdminLayout
            title="Status pages"
            actions={
                <Link href="/admin/status-pages/create" className="nm-btn nm-btn-primary">
                    New status page
                </Link>
            }
        >
            <div className="flex">
                <SearchBox path="/admin/status-pages" filters={filters} label="Search status pages" />
            </div>
            <Table
                sorting={{ path: '/admin/status-pages', filters, fallback: ['name', 'asc'] }}
                bulk={{
                    href: '/admin/status-pages',
                    noun: 'status page',
                    names: Object.fromEntries(pages.data.map((page) => [page.id, page.name])),
                }}
                columns={[
                    { label: 'Name', sort: 'name' },
                    'Status',
                    'Custom domain',
                    'Monitors',
                    { label: 'Updated', sort: 'updated_at', desc: true },
                    '',
                ]}
                empty="No status pages yet."
            >
                {pages.data.map((page) => (
                    <tr key={page.id}>
                        <td>
                            <Link href={`/admin/status-pages/${page.id}/edit`} className="nm-link">
                                {page.name}
                            </Link>
                            <div className="nm-muted font-mono text-xs">{page.path}</div>
                        </td>
                        <td>
                            <div className="flex gap-1.5">
                                <Badge color={page.published ? 'success' : 'gray'}>
                                    {page.published ? 'Published' : 'Draft'}
                                </Badge>
                                {page.protected && <Badge color="info">Password</Badge>}
                            </div>
                        </td>
                        <td>{page.custom_domain ?? '—'}</td>
                        <td>{page.monitor_count}</td>
                        <td>
                            <Time value={page.updated_at} />
                        </td>
                        <RowActions>
                            {page.published && (
                                <a
                                    href={page.path}
                                    target="_blank"
                                    rel="noreferrer"
                                    className="nm-btn nm-btn-ghost nm-btn-sm"
                                >
                                    View
                                </a>
                            )}
                            <DeleteAction small href={`/admin/status-pages/${page.id}`} name={page.name} />
                        </RowActions>
                    </tr>
                ))}
            </Table>
            <Pagination page={pages} />
        </AdminLayout>
    );
}
