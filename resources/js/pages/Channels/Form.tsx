import { router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Grid, Input, ResourceForm, Select } from '@/components/form';
import { Action, API_MANAGED_NOTICE, DeleteAction, Notice, Panel, RowActions, Table, Time } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';

type Channel = {
    id: string | null;
    name: string;
    type: string;
    minimum_open_seconds: number | string;
    config: Record<string, string>;
};

type FieldInfo = {
    key: string;
    label: string;
    kind: 'email' | 'url' | 'password' | 'text' | 'number' | 'select';
    options: string[];
    required: boolean;
};

type TypeInfo = { value: string; label: string; fields: FieldInfo[] };

type Push = {
    public_key: string | null;
    devices: {
        id: string;
        endpoint_hash: string;
        user: string | null;
        user_agent: string | null;
        created_at: string;
    }[];
};

const SETUP: Record<string, string> = {
    mail: 'Send alerts to one inbox. Set a mail server here, or leave the host blank to use the environment.',
    slack: 'Post alerts to a Slack channel with an incoming webhook.',
    microsoft_teams: 'Post alerts to a Teams channel with an incoming webhook.',
    discord: 'Post alerts to a Discord channel with a webhook.',
    webhook: 'POST JSON to your own endpoint when a monitor changes state.',
    pagerduty: 'Open and resolve incidents with the PagerDuty Events API v2.',
    web_push: 'Push notifications to browsers that enable this channel. Save first, then enable a device.',
};

const HINTS: Record<string, [string, string?]> = {
    to: ['ops@example.com', 'One address per channel.'],
    host: ['smtp.example.com', 'Leave blank to use the environment mail server.'],
    port: ['587', 'Defaults to 587 when a host is set.'],
    password: ['', 'Leave blank if the server needs no authentication.'],
    encryption: ['Automatic', 'TLS is STARTTLS (usually 587). SSL is SMTPS (usually 465).'],
    from_address: ['alerts@example.com', 'Leave blank to use the environment sender.'],
    from_name: ['Nominal'],
    url: ['https://example.com/hooks/nominal', 'Nominal POSTs JSON with event, headline, monitor, and result.'],
    routing_key: ['', 'The 32-character Events API v2 integration key from the service.'],
    slack: ['https://hooks.slack.com/services/…', 'Incoming Webhooks app → Webhook URL.'],
    microsoft_teams: ['https://outlook.office.com/webhook/…', 'An incoming webhook or Workflows webhook URL.'],
    discord: ['https://discord.com/api/webhooks/…', 'Channel settings → Integrations → Webhooks.'],
};

function decodeKey(key: string): Uint8Array<ArrayBuffer> {
    const raw = atob(key.replace(/-/g, '+').replace(/_/g, '/'));
    return Uint8Array.from(raw, (character) => character.charCodeAt(0));
}

async function hash(value: string): Promise<string> {
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(value));
    return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, '0')).join('');
}

async function currentSubscription(): Promise<PushSubscription | null> {
    const registration = await navigator.serviceWorker.register('/sw.js');
    await navigator.serviceWorker.ready;
    return registration.pushManager.getSubscription();
}

function Devices({ base, push }: { base: string; push: Push }) {
    const [supported, setSupported] = useState<boolean | null>(null);
    const [current, setCurrent] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const device = push.devices.find((candidate) => candidate.endpoint_hash === current);

    useEffect(() => {
        const available = 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;
        setSupported(available);
        if (available) {
            currentSubscription()
                .then(async (subscription) => setCurrent(subscription ? await hash(subscription.endpoint) : null))
                .catch((reason: Error) => setError(reason.message));
        }
    }, []);

    const visit = (method: 'post' | 'delete', url: string, data = {}) =>
        new Promise<void>((resolve) => {
            router.visit(url, {
                method,
                data,
                preserveScroll: true,
                onError: (errors) => setError(Object.values(errors)[0] ?? 'Something went wrong.'),
                onFinish: () => resolve(),
            });
        });

    const run = async (work: () => Promise<void>) => {
        setBusy(true);
        setError(null);
        try {
            await work();
        } catch (reason) {
            setError(reason instanceof Error ? reason.message : 'Something went wrong.');
        } finally {
            setBusy(false);
        }
    };

    const enable = () =>
        run(async () => {
            if ((await Notification.requestPermission()) !== 'granted') {
                throw new Error('Notification permission was not granted.');
            }
            // A browser holds one subscription, and it is tied to one channel's key.
            await (await currentSubscription())?.unsubscribe();
            const registration = await navigator.serviceWorker.ready;
            const subscription = await registration.pushManager.subscribe({
                userVisibleOnly: true,
                applicationServerKey: decodeKey(push.public_key ?? ''),
            });
            const { keys } = subscription.toJSON();
            setCurrent(await hash(subscription.endpoint));
            await visit('post', `${base}/devices`, {
                endpoint: subscription.endpoint,
                public_key: keys?.p256dh,
                auth_token: keys?.auth,
            });
        });

    const disable = (id: string) =>
        run(async () => {
            await (await currentSubscription())?.unsubscribe();
            setCurrent(null);
            await visit('delete', `${base}/devices/${id}`);
        });

    return (
        <Panel
            title="Devices"
            description="Enable this browser to receive notifications when monitors alert on this channel."
            actions={
                supported &&
                (device ? (
                    <button
                        type="button"
                        className="nm-btn nm-btn-ghost"
                        disabled={busy}
                        onClick={() => void disable(device.id)}
                    >
                        Disable on this device
                    </button>
                ) : (
                    <button
                        type="button"
                        className="nm-btn nm-btn-primary"
                        disabled={busy || !push.public_key}
                        onClick={() => void enable()}
                    >
                        Enable on this device
                    </button>
                ))
            }
        >
            <div className="flex flex-col gap-3">
                {supported === false && (
                    <p className="nm-muted text-sm">
                        This browser can't receive push notifications here. Push needs HTTPS or localhost.
                    </p>
                )}
                {error && <p className="nm-error">{error}</p>}
                <Table columns={['User', 'Browser', 'Added', '']} empty="No devices subscribed yet.">
                    {push.devices.map((row) => (
                        <tr key={row.id}>
                            <td>
                                {row.user ?? 'Local operator'}
                                {row.id === device?.id && <span className="nm-muted"> (this device)</span>}
                            </td>
                            <td className="nm-muted max-w-xs truncate" title={row.user_agent ?? ''}>
                                {row.user_agent ?? '—'}
                            </td>
                            <td>
                                <Time value={row.created_at} />
                            </td>
                            <RowActions>
                                <Action
                                    small
                                    variant="danger"
                                    method="delete"
                                    href={`${base}/devices/${row.id}`}
                                    label="Remove"
                                    confirm={{
                                        title: 'Remove this device?',
                                        body: 'It stops receiving notifications.',
                                    }}
                                />
                            </RowActions>
                        </tr>
                    ))}
                </Table>
            </div>
        </Panel>
    );
}

export default function Form({
    channel,
    push,
    types,
    readOnly,
}: {
    channel: Channel;
    push: Push | null;
    types: TypeInfo[];
    readOnly: boolean;
}) {
    const form = useResourceForm('/admin/settings/channels', channel.id, channel, (data) => {
        const fields = types.find((type) => type.value === data.type)?.fields ?? [];
        return {
            ...data,
            config: Object.fromEntries(fields.map((field) => [field.key, data.config[field.key] ?? ''])),
        };
    });
    const { data, errors, bind, set } = form;
    const type = types.find((candidate) => candidate.value === data.type) ?? types[0];
    const base = `/admin/settings/channels/${channel.id}`;

    return (
        <AdminLayout
            narrow
            title={channel.id ? channel.name : 'New notification channel'}
            back={{ href: '/admin/settings/channels', label: 'Notification channels' }}
            actions={
                channel.id && (
                    <>
                        <Action href={`${base}/test`} label="Send test" />
                        {push && (
                            <Action
                                href={`${base}/regenerate-keys`}
                                label="Regenerate keys"
                                variant="danger"
                                confirm={{
                                    title: 'Regenerate keys?',
                                    body: 'Every device stops receiving notifications until it is enabled again.',
                                }}
                            />
                        )}
                        {!readOnly && <DeleteAction href={base} name={channel.name} />}
                    </>
                )
            }
        >
            {readOnly && <Notice>{API_MANAGED_NOTICE}</Notice>}
            {channel.id && !readOnly && <p className="nm-muted -mt-3 text-sm">Tests use the saved settings.</p>}
            <ResourceForm
                form={form}
                readOnly={readOnly}
                cancel="/admin/settings/channels"
                submitLabel={channel.id ? 'Save changes' : 'Create channel'}
            >
                <Panel title="Channel">
                    <Grid>
                        <Input required label="Name" {...bind('name')} />
                        <Select label="Type" options={types} {...bind('type')} />
                        <Input
                            required
                            type="number"
                            min={0}
                            max={86400}
                            label="Minimum open time (seconds)"
                            hint="How long an alert stays open before it can resolve. 0 resolves right away."
                            {...bind('minimum_open_seconds')}
                        />
                    </Grid>
                </Panel>
                <Panel title="Setup" description={SETUP[type.value]}>
                    {type.fields.length > 0 && (
                        <Grid>
                            {type.fields.map((field) => {
                                const [placeholder, hint] = HINTS[field.key] ?? HINTS[type.value] ?? [''];
                                const shared = {
                                    label: field.label,
                                    hint,
                                    placeholder,
                                    required: field.required,
                                    wide: type.fields.length === 1,
                                    value: data.config[field.key] ?? '',
                                    error: errors[`config.${field.key}`],
                                    onChange: (value: string) => set('config', { ...data.config, [field.key]: value }),
                                };
                                return field.kind === 'select' ? (
                                    <Select
                                        key={field.key}
                                        {...shared}
                                        options={field.options.map((value) => ({
                                            value,
                                            label: value === 'none' ? 'None' : value.toUpperCase(),
                                        }))}
                                    />
                                ) : (
                                    <Input
                                        key={field.key}
                                        {...shared}
                                        type={field.kind}
                                        autoComplete={field.kind === 'password' ? 'new-password' : 'off'}
                                    />
                                );
                            })}
                        </Grid>
                    )}
                </Panel>
            </ResourceForm>
            {push && <Devices base={base} push={push} />}
        </AdminLayout>
    );
}
