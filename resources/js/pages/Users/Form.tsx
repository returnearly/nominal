import { usePage } from '@inertiajs/react';

import { Grid, Input, ResourceForm } from '@/components/form';
import { DeleteAction, Panel } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import type { SharedUser } from '@/types';

export default function Form({ user }: { user: SharedUser | null }) {
    const { auth } = usePage().props;
    const form = useResourceForm('/admin/settings/users', user?.id, {
        name: user?.name ?? '',
        email: user?.email ?? '',
        password: '',
        password_confirmation: '',
    });
    const { bind } = form;
    const login = auth.interfaceAuth === 'login';
    const required = login && !user;

    return (
        <AdminLayout
            narrow
            title={user ? `Edit ${user.name}` : 'New user'}
            back={{ href: '/admin/settings/users', label: 'Users' }}
            actions={
                user &&
                user.id !== auth.user?.id && (
                    <DeleteAction
                        href={`/admin/settings/users/${user.id}`}
                        name={user.name}
                        body="This also revokes the user's API tokens."
                    />
                )
            }
        >
            <ResourceForm
                form={form}
                cancel="/admin/settings/users"
                submitLabel={user ? 'Save changes' : 'Create user'}
            >
                <Panel>
                    <Grid>
                        <Input required label="Name" {...bind('name')} />
                        <Input required type="email" label="Email" autoComplete="off" {...bind('email')} />
                        <Input
                            type="password"
                            autoComplete="new-password"
                            required={required}
                            label="Password"
                            hint={
                                !login
                                    ? `Unused while interface authentication is ${auth.interfaceAuth}.`
                                    : user
                                      ? 'Leave blank to keep the current password.'
                                      : 'At least 8 characters.'
                            }
                            {...bind('password')}
                        />
                        <Input
                            type="password"
                            autoComplete="new-password"
                            required={required || Boolean(form.data.password)}
                            label="Confirm password"
                            {...bind('password_confirmation')}
                        />
                    </Grid>
                </Panel>
            </ResourceForm>
        </AdminLayout>
    );
}
