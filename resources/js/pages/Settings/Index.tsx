import { Form, Head, Link } from '@inertiajs/react';

import AdminLayout from '../../layouts/AdminLayout';
import type { ApiTokenRow, NotificationChannelRow, ProbeRow, UserRow } from '../../types';

type Props = {
    general: {
        interfaceAuth: string;
        apiManaged: boolean;
        probeRegion: string;
        metricsPrefix: string;
    };
    tokens: ApiTokenRow[];
    channels: NotificationChannelRow[];
    probes: ProbeRow[];
    users: UserRow[];
};

export default function Index({ general, tokens, channels, probes, users }: Props) {
    return (
        <AdminLayout title="Settings">
            <Head title="Settings" />

            <section className="nm-panel mb-6 rounded-xl p-5">
                <h2 className="mb-3 text-lg font-semibold">General</h2>
                <dl className="grid gap-3 text-sm sm:grid-cols-2">
                    <div>
                        <dt className="text-nm-cream/45">Interface auth</dt>
                        <dd className="font-mono">{general.interfaceAuth}</dd>
                    </div>
                    <div>
                        <dt className="text-nm-cream/45">API managed</dt>
                        <dd>{general.apiManaged ? 'Yes' : 'No'}</dd>
                    </div>
                    <div>
                        <dt className="text-nm-cream/45">Probe region</dt>
                        <dd className="font-mono">{general.probeRegion}</dd>
                    </div>
                    <div>
                        <dt className="text-nm-cream/45">Metrics prefix</dt>
                        <dd className="font-mono">{general.metricsPrefix}</dd>
                    </div>
                </dl>
            </section>

            <section className="nm-panel mb-6 rounded-xl p-5">
                <div className="mb-3 flex items-center justify-between gap-3">
                    <h2 className="text-lg font-semibold">API tokens</h2>
                </div>
                <Form action="/admin/settings/tokens" method="post" className="mb-4 flex flex-wrap gap-3">
                    {({ processing }) => (
                        <>
                            <input className="nm-input max-w-xs" name="name" placeholder="Token name" required />
                            <button className="nm-btn nm-btn-primary" type="submit" disabled={processing}>
                                Create token
                            </button>
                        </>
                    )}
                </Form>
                <ul className="space-y-2 text-sm">
                    {tokens.map((token) => (
                        <li
                            key={token.id}
                            className="flex flex-wrap items-center justify-between gap-2 border-t border-nm-celadon/10 py-2"
                        >
                            <div>
                                <div className="font-medium">{token.name}</div>
                                <div className="text-xs text-nm-cream/50">
                                    Created {token.created_at}
                                    {token.last_used_at ? ` · Last used ${token.last_used_at}` : ''}
                                </div>
                            </div>
                            <Link
                                href={`/admin/settings/tokens/${token.id}`}
                                method="delete"
                                as="button"
                                className="nm-btn nm-btn-danger !py-1.5 !text-xs"
                            >
                                Revoke
                            </Link>
                        </li>
                    ))}
                </ul>
            </section>

            <div className="grid gap-6 lg:grid-cols-3">
                <section className="nm-panel rounded-xl p-5">
                    <h2 className="mb-3 text-lg font-semibold">Notification channels</h2>
                    <ul className="space-y-2 text-sm">
                        {channels.map((channel) => (
                            <li key={channel.id} className="border-t border-nm-celadon/10 py-2">
                                <div className="font-medium">{channel.name}</div>
                                <div className="text-xs text-nm-cream/55">
                                    {channel.type} · {channel.destination ?? '—'}
                                </div>
                            </li>
                        ))}
                    </ul>
                </section>
                <section className="nm-panel rounded-xl p-5">
                    <h2 className="mb-3 text-lg font-semibold">Probes</h2>
                    <ul className="space-y-2 text-sm">
                        {probes.map((probe) => (
                            <li key={probe.id} className="border-t border-nm-celadon/10 py-2">
                                <div className="font-medium">
                                    {probe.name}
                                    {probe.is_default ? ' · default' : ''}
                                </div>
                                <div className="font-mono text-xs text-nm-cream/55">
                                    {probe.slug} → {probe.queue}
                                </div>
                            </li>
                        ))}
                    </ul>
                </section>
                <section className="nm-panel rounded-xl p-5">
                    <h2 className="mb-3 text-lg font-semibold">Users</h2>
                    <ul className="space-y-2 text-sm">
                        {users.map((user) => (
                            <li key={user.id} className="border-t border-nm-celadon/10 py-2">
                                <div className="font-medium">{user.name}</div>
                                <div className="text-xs text-nm-cream/55">{user.email}</div>
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </AdminLayout>
    );
}
