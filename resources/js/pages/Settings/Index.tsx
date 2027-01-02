import { usePage } from '@inertiajs/react';
import { useState } from 'react';

import { Grid, Input, Select } from '@/components/form';
import { Action, API_MANAGED_NOTICE, CopyField, Modal, Panel, RowActions, Table, Time } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import type { Choice } from '@/types';

type Props = {
    general: {
        interface_auth: string;
        operator_name: string;
        operator_email: string;
        api_managed: boolean;
        probe_region: string;
        metrics_prefix: string;
    };
    tokens: { id: number; name: string; user: string | null; last_used_at: string | null; created_at: string }[];
    users: Choice[];
};

export default function Index({ general, tokens, users }: Props) {
    const { props, flash } = usePage();
    const [creating, setCreating] = useState(false);
    const [search, setSearch] = useState('');
    const needle = search.trim().toLowerCase();
    const shown = tokens.filter((row) => `${row.name} ${row.user ?? ''}`.toLowerCase().includes(needle));
    const [dismissed, setDismissed] = useState<string | null>(null);
    const token = flash.token && flash.token !== dismissed ? flash.token : null;
    const form = useResourceForm('/admin/settings/tokens', null, {
        name: 'terraform',
        user_id: String(props.auth.user?.id ?? ''),
    });

    const facts: [string, string][] = [['Interface authentication', general.interface_auth]];
    if (general.interface_auth === 'none') {
        facts.push(['Anonymous operator', `${general.operator_name} (${general.operator_email})`]);
    }
    facts.push(['API-managed resources', general.api_managed ? 'On' : 'Off']);
    facts.push(['Default probe region', general.probe_region]);
    facts.push(['Metrics prefix', general.metrics_prefix]);

    return (
        <AdminLayout title="Settings">
            <Panel title="Instance" description="These values come from environment configuration.">
                <Grid>
                    {facts.map(([label, value]) => (
                        <div key={label} className="text-sm">
                            <div className="nm-muted">{label}</div>
                            <div className="mt-0.5 font-medium">{value}</div>
                        </div>
                    ))}
                </Grid>
                {general.api_managed && <p className="nm-muted mt-4 text-sm">{API_MANAGED_NOTICE}</p>}
            </Panel>

            <div className="flex flex-col gap-3">
                <div className="flex items-end justify-between gap-3">
                    <div>
                        <h2 className="font-semibold">API tokens</h2>
                        <p className="nm-muted text-sm">Tokens authenticate requests to the GraphQL API.</p>
                    </div>
                    <button type="button" className="nm-btn nm-btn-primary" onClick={() => setCreating(true)}>
                        Create token
                    </button>
                </div>
                {tokens.length > 0 && (
                    <input
                        type="search"
                        aria-label="Search tokens"
                        placeholder="Search tokens"
                        className="nm-input"
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                    />
                )}
                <Table
                    columns={['Name', 'User', 'Last used', 'Created', '']}
                    empty={tokens.length > 0 ? 'Nothing matches this search.' : 'No API tokens yet.'}
                >
                    {shown.map((row) => (
                        <tr key={row.id}>
                            <td className="font-semibold">{row.name}</td>
                            <td>{row.user ?? '—'}</td>
                            <td>
                                <Time value={row.last_used_at} />
                            </td>
                            <td>
                                <Time value={row.created_at} />
                            </td>
                            <RowActions>
                                <Action
                                    small
                                    variant="danger"
                                    method="delete"
                                    href={`/admin/settings/tokens/${row.id}`}
                                    label="Revoke"
                                    confirm={{
                                        title: `Revoke ${row.name}?`,
                                        body: 'Anything using this token loses access immediately.',
                                    }}
                                />
                            </RowActions>
                        </tr>
                    ))}
                </Table>
            </div>

            <Modal open={creating} title="Create API token" onClose={() => setCreating(false)}>
                <form
                    onSubmit={(event) => {
                        form.submit(event);
                        setCreating(false);
                        form.reset();
                    }}
                    className="flex flex-col gap-4"
                >
                    <Input required label="Name" {...form.bind('name')} />
                    <Select label="User" options={users} {...form.bind('user_id')} />
                    <div className="flex justify-end gap-2">
                        <button type="button" className="nm-btn nm-btn-ghost" onClick={() => setCreating(false)}>
                            Cancel
                        </button>
                        <button type="submit" className="nm-btn nm-btn-primary" disabled={form.processing}>
                            Create
                        </button>
                    </div>
                </form>
            </Modal>
            <Modal open={Boolean(token)} title="API token created" onClose={() => setDismissed(token)}>
                <p className="nm-muted text-sm">Copy this token now. It won't be shown again.</p>
                <CopyField label="Token" value={token ?? ''} />
                <button type="button" className="nm-btn nm-btn-primary self-end" onClick={() => setDismissed(token)}>
                    Done
                </button>
            </Modal>
        </AdminLayout>
    );
}
