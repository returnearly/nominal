import { Link, usePage } from '@inertiajs/react';

import { Badge, DeleteAction, Notice, Pagination, RowActions, Table, Time } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { Paginated, SharedUser } from '@/types';

export default function Index({ users }: { users: Paginated<SharedUser & { created_at: string }> }) {
    const { auth } = usePage().props;

    return (
        <AdminLayout
            title="Users"
            actions={
                <Link href="/admin/settings/users/create" className="nm-btn nm-btn-primary">
                    New user
                </Link>
            }
        >
            {auth.interfaceAuth === 'none' && (
                <Notice tone="warning">
                    Interface authentication is disabled. Visitors are signed in as the local operator, and these
                    accounts don't control who can reach the admin.
                </Notice>
            )}
            <Table columns={['Name', 'Email', 'Created', '']}>
                {users.data.map((user) => (
                    <tr key={user.id}>
                        <td>
                            <Link href={`/admin/settings/users/${user.id}/edit`} className="nm-link mr-2">
                                {user.name}
                            </Link>
                            {user.id === auth.user?.id && <Badge>You</Badge>}
                        </td>
                        <td>{user.email}</td>
                        <td>
                            <Time value={user.created_at} />
                        </td>
                        <RowActions>
                            {user.id !== auth.user?.id && (
                                <DeleteAction
                                    small
                                    href={`/admin/settings/users/${user.id}`}
                                    name={user.name}
                                    body="This also revokes the user's API tokens."
                                />
                            )}
                        </RowActions>
                    </tr>
                ))}
            </Table>
            <Pagination page={users} />
        </AdminLayout>
    );
}
