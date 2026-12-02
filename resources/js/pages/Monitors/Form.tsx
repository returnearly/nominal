import { Form, Head, Link } from '@inertiajs/react';

import AdminLayout from '../../layouts/AdminLayout';

type Option = { value: string; label: string };

type Props = {
    mode: 'create' | 'edit';
    monitor?: {
        id: string;
        name: string;
        description: string | null;
        tags: string[];
        type: string;
        target: string;
        method: string | null;
        interval_seconds: number;
        timeout_seconds: number;
        enabled: boolean;
        follow_redirects: boolean;
        verify_tls: boolean;
        request_body: string | null;
        conditions: string[];
        dns_query_name: string | null;
        dns_query_type: string | null;
        ip_family: string;
    };
    types: Option[];
    methods: Option[];
    ipFamilies: Option[];
};

export default function MonitorForm({ mode, monitor, types, methods, ipFamilies }: Props) {
    const action = mode === 'create' ? '/admin/monitors' : `/admin/monitors/${monitor?.id}`;
    const method = mode === 'create' ? 'post' : 'put';

    return (
        <AdminLayout title={mode === 'create' ? 'New monitor' : `Edit ${monitor?.name}`}>
            <Head title={mode === 'create' ? 'New monitor' : 'Edit monitor'} />
            <Form action={action} method={method} className="nm-panel mx-auto max-w-3xl space-y-5 rounded-xl p-6">
                {({ errors, processing }) => (
                    <>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <label className="space-y-1.5 text-sm sm:col-span-2">
                                <span>Name</span>
                                <input className="nm-input" name="name" defaultValue={monitor?.name ?? ''} required />
                                {errors.name && <span className="text-nm-down">{errors.name}</span>}
                            </label>
                            <label className="space-y-1.5 text-sm sm:col-span-2">
                                <span>Description</span>
                                <textarea
                                    className="nm-input min-h-20"
                                    name="description"
                                    defaultValue={monitor?.description ?? ''}
                                />
                            </label>
                            <label className="space-y-1.5 text-sm">
                                <span>Type</span>
                                <select
                                    className="nm-input"
                                    name="type"
                                    defaultValue={monitor?.type ?? 'http'}
                                    required
                                >
                                    {types.map((type) => (
                                        <option key={type.value} value={type.value}>
                                            {type.label}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            <label className="space-y-1.5 text-sm">
                                <span>Method</span>
                                <select className="nm-input" name="method" defaultValue={monitor?.method ?? 'GET'}>
                                    {methods.map((methodOption) => (
                                        <option key={methodOption.value} value={methodOption.value}>
                                            {methodOption.label}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            <label className="space-y-1.5 text-sm sm:col-span-2">
                                <span>Target</span>
                                <input
                                    className="nm-input"
                                    name="target"
                                    defaultValue={monitor?.target ?? ''}
                                    required
                                />
                                {errors.target && <span className="text-nm-down">{errors.target}</span>}
                            </label>
                            <label className="space-y-1.5 text-sm">
                                <span>Interval (seconds)</span>
                                <input
                                    className="nm-input"
                                    type="number"
                                    name="interval_seconds"
                                    defaultValue={monitor?.interval_seconds ?? 60}
                                    min={5}
                                />
                            </label>
                            <label className="space-y-1.5 text-sm">
                                <span>Timeout (seconds)</span>
                                <input
                                    className="nm-input"
                                    type="number"
                                    name="timeout_seconds"
                                    defaultValue={monitor?.timeout_seconds ?? 10}
                                    min={1}
                                />
                            </label>
                            <label className="space-y-1.5 text-sm">
                                <span>IP family</span>
                                <select
                                    className="nm-input"
                                    name="ip_family"
                                    defaultValue={monitor?.ip_family ?? 'any'}
                                >
                                    {ipFamilies.map((family) => (
                                        <option key={family.value} value={family.value}>
                                            {family.label}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            <label className="space-y-1.5 text-sm">
                                <span>Tags (comma-separated)</span>
                                <input
                                    className="nm-input"
                                    name="tags"
                                    defaultValue={(monitor?.tags ?? []).join(', ')}
                                />
                            </label>
                            <label className="space-y-1.5 text-sm sm:col-span-2">
                                <span>Request body</span>
                                <textarea
                                    className="nm-input min-h-24 font-mono text-xs"
                                    name="request_body"
                                    defaultValue={monitor?.request_body ?? ''}
                                />
                            </label>
                            <label className="space-y-1.5 text-sm sm:col-span-2">
                                <span>Conditions (one per line)</span>
                                <textarea
                                    className="nm-input min-h-28 font-mono text-xs"
                                    name="conditions"
                                    defaultValue={(monitor?.conditions ?? ['[STATUS] == 200']).join('\n')}
                                />
                            </label>
                        </div>

                        <div className="flex flex-wrap gap-4 text-sm">
                            <label className="flex items-center gap-2">
                                <input
                                    type="checkbox"
                                    name="enabled"
                                    value="1"
                                    defaultChecked={monitor?.enabled ?? true}
                                />
                                Enabled
                            </label>
                            <label className="flex items-center gap-2">
                                <input
                                    type="checkbox"
                                    name="follow_redirects"
                                    value="1"
                                    defaultChecked={monitor?.follow_redirects ?? true}
                                />
                                Follow redirects
                            </label>
                            <label className="flex items-center gap-2">
                                <input
                                    type="checkbox"
                                    name="verify_tls"
                                    value="1"
                                    defaultChecked={monitor?.verify_tls ?? true}
                                />
                                Verify TLS
                            </label>
                        </div>

                        <div className="flex gap-3">
                            <button type="submit" className="nm-btn nm-btn-primary" disabled={processing}>
                                {processing ? 'Saving…' : 'Save monitor'}
                            </button>
                            <Link href="/admin/monitors" className="nm-btn nm-btn-ghost">
                                Cancel
                            </Link>
                        </div>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}
