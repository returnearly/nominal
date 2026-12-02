import { Head, Link } from '@inertiajs/react';

import AdminLayout from '../../layouts/AdminLayout';
import type { StatusPageRow } from '../../types';

export default function Index({ pages }: { pages: StatusPageRow[] }) {
    return (
        <AdminLayout title="Status Pages">
            <Head title="Status Pages" />
            <div className="nm-panel overflow-hidden rounded-xl">
                <table className="min-w-full text-left text-sm">
                    <thead className="text-xs uppercase tracking-wide text-nm-cream/45">
                        <tr>
                            <th className="px-4 py-2">Name</th>
                            <th className="px-4 py-2">Slug</th>
                            <th className="px-4 py-2">Published</th>
                            <th className="px-4 py-2">Domain</th>
                            <th className="px-4 py-2">Monitors</th>
                        </tr>
                    </thead>
                    <tbody>
                        {pages.map((page) => (
                            <tr key={page.id} className="border-t border-nm-celadon/10">
                                <td className="px-4 py-2">
                                    <Link
                                        className="text-nm-celadon-mid hover:underline"
                                        href={`/status/${page.slug}`}
                                        target="_blank"
                                    >
                                        {page.name}
                                    </Link>
                                </td>
                                <td className="px-4 py-2 font-mono text-xs">{page.slug}</td>
                                <td className="px-4 py-2">{page.published ? 'Yes' : 'No'}</td>
                                <td className="px-4 py-2 font-mono text-xs">{page.custom_domain ?? '—'}</td>
                                <td className="px-4 py-2">{page.monitor_count}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </AdminLayout>
    );
}
