import { Link, usePage } from '@inertiajs/react';

import { API_MANAGED_NOTICE, Badge, DeleteAction, Notice, Pagination, RowActions, Table, Time } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { Paginated } from '@/types';

type Row = {
    id: string;
    name: string;
    type_label: string;
    color: string;
    destination: string | null;
    monitor_count: number;
    updated_at: string;
};

export default function Index({ channels }: { channels: Paginated<Row> }) {
    const { apiManaged } = usePage().props.nominal;

    return (
        <AdminLayout
            title="Notification channels"
            actions={
                !apiManaged && (
                    <Link href="/admin/settings/channels/create" className="nm-btn nm-btn-primary">
                        New channel
                    </Link>
                )
            }
        >
            {apiManaged && <Notice>{API_MANAGED_NOTICE}</Notice>}
            <Table columns={['Name', 'Type', 'Destination', 'Monitors', 'Updated', '']} empty="No channels yet.">
                {channels.data.map((channel) => (
                    <tr key={channel.id}>
                        <td>
                            <Link href={`/admin/settings/channels/${channel.id}/edit`} className="nm-link">
                                {channel.name}
                            </Link>
                        </td>
                        <td>
                            <Badge color={channel.color}>{channel.type_label}</Badge>
                        </td>
                        <td>{channel.destination ?? '—'}</td>
                        <td>{channel.monitor_count}</td>
                        <td>
                            <Time value={channel.updated_at} />
                        </td>
                        <RowActions>
                            {!apiManaged && (
                                <DeleteAction
                                    small
                                    href={`/admin/settings/channels/${channel.id}`}
                                    name={channel.name}
                                />
                            )}
                        </RowActions>
                    </tr>
                ))}
            </Table>
            <Pagination page={channels} />
        </AdminLayout>
    );
}
