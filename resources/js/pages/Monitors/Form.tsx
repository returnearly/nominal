import { Link } from '@inertiajs/react';

import {
    Grid,
    Input,
    MultiSelect,
    ResourceForm,
    SecretInput,
    Select,
    TagsInput,
    Textarea,
    Toggle,
} from '@/components/form';
import { API_MANAGED_NOTICE, CopyField, DeleteAction, Notice, Panel } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import { slugify } from '@/lib/format';
import type { Choice, MonitorType } from '@/types';

type Header = { name: string; value: string };

type AlertPolicy = {
    channel_id: string;
    failure_threshold: number | string;
    success_threshold: number | string;
    send_on_resolved: boolean;
    reminder_interval_seconds: number | string | null;
};

type Monitor = {
    id: string | null;
    name: string;
    description: string | null;
    tags: string[];
    type: MonitorType;
    target: string;
    method: string | null;
    ip_family: string;
    interval_seconds: number | string;
    timeout_seconds: number | string;
    retention_days: number | string;
    enabled: boolean;
    follow_redirects: boolean;
    verify_tls: boolean;
    starttls: string;
    request_body_encoding: string;
    heartbeat_grace_seconds: number | string;
    proxy_url: string | null;
    request_headers: Header[];
    request_body: string | null;
    dns_query_name: string | null;
    dns_query_type: string | null;
    heartbeat_slug: string | null;
    heartbeat_slug_enabled: boolean;
    conditions: string[];
    probe_ids: string[];
    channel_ids: string[];
    alert_policies: AlertPolicy[];
};

type TypeInfo = {
    value: MonitorType;
    label: string;
    http: boolean;
    headers: boolean;
    body: boolean;
    dns: boolean;
    tls: boolean;
    proxy: boolean;
    database: boolean;
    outbound: boolean;
    failure_threshold: number;
    success_threshold: number;
    conditions: string[];
    placeholders: string[];
};

type Placeholders = Record<string, { comparators: string[]; comparator: string; value: string }>;

type ConditionFunction = '' | 'has' | 'len';

type BuiltCondition = {
    raw?: undefined;
    fn: ConditionFunction;
    placeholder: string;
    path: string;
    comparator: string;
    value: string;
};

type Condition = { raw: string } | BuiltCondition;

const FUNCTIONS: Choice[] = [
    { value: '', label: 'Value' },
    { value: 'has', label: 'has()' },
    { value: 'len', label: 'len()' },
];
const LENGTH_COMPARATORS = ['>', '>=', '<', '<=', '==', '!='];

const TARGETS: Record<MonitorType, string> = {
    http: 'https://example.com/health',
    graphql: 'https://example.com/graphql',
    ping: 'example.com',
    tcp: 'tcp://db.example.com:5432',
    dns: '1.1.1.1',
    tls: 'tls://db.example.com:5432',
    heartbeat: '',
    udp: 'udp://dns.example.com:53',
    websocket: 'wss://example.com/socket',
    mysql: 'mysql://user:pass@db.example.com:3306/app',
    redis: 'redis://:pass@cache.example.com:6379/0',
    postgres: 'postgres://user:pass@db.example.com:5432/app',
};

const BODIES: Partial<Record<MonitorType, string>> = {
    graphql: 'Sent as {"query": "..."} with Content-Type application/json.',
    mysql: 'Optional SQL. Defaults to version, plus a table list when a database is set.',
    postgres: 'Optional SQL. Defaults to version, plus a table list when a database is set.',
    redis: 'Optional Redis command (PING, INFO, DBSIZE). Defaults to PING, INFO, and DBSIZE.',
    udp: 'Optional payload. The check waits for a reply. Left empty on port 123, it sends an NTP request.',
};

function parse(expression: string, known: Placeholders): Condition {
    const match =
        /^\s*(?:(has|len)\(\s*(\[[A-Z_]+\])([.[]\S*?)?\s*\)|(\[[A-Z_]+\])([.[]\S*?)?)\s*(==|!=|<=|>=|<|>)\s*(.*?)\s*$/s.exec(
            expression,
        );
    if (!match) {
        return { raw: expression };
    }
    const fn = (match[1] ?? '') as ConditionFunction;
    const placeholder = match[2] ?? match[4];
    const path = match[3] ?? match[5] ?? '';
    if (!known[placeholder] || (path && placeholder !== '[BODY]')) {
        return { raw: expression };
    }
    return { fn, placeholder, path, comparator: match[6], value: match[7] };
}

function normalizePath(path: string): string {
    const trimmed = path.trim();
    return trimmed && !/^[.[]/.test(trimmed) ? `.${trimmed}` : trimmed;
}

function compose(condition: Condition): string {
    if (condition.raw !== undefined) {
        return condition.raw;
    }
    const target = `${condition.placeholder}${condition.placeholder === '[BODY]' ? normalizePath(condition.path) : ''}`;
    const left = condition.fn ? `${condition.fn}(${target})` : target;
    return `${left} ${condition.comparator} ${condition.value}`.trim();
}

function comparators(condition: BuiltCondition, known: Placeholders): string[] {
    if (condition.fn === 'has') {
        return ['==', '!='];
    }
    return condition.fn === 'len' ? LENGTH_COMPARATORS : known[condition.placeholder].comparators;
}

function build(fn: ConditionFunction, placeholder: string, path: string, known: Placeholders): BuiltCondition {
    const defaults = {
        '': { comparator: known[placeholder].comparator, value: known[placeholder].value },
        has: { comparator: '==', value: 'true' },
        len: { comparator: '>', value: '0' },
    }[fn];
    return { fn, placeholder, path: placeholder === '[BODY]' ? path : '', ...defaults };
}

function defaultPolicy(channel_id: string, type: TypeInfo): AlertPolicy {
    return {
        channel_id,
        failure_threshold: type.failure_threshold,
        success_threshold: type.success_threshold,
        send_on_resolved: true,
        reminder_interval_seconds: null,
    };
}

function payloadHint(type: TypeInfo, encoding: string): string | undefined {
    if (type.value === 'udp' && encoding !== 'text') {
        return `Bytes written as ${encoding === 'hex' ? 'hex, such as 1b00ff' : 'base64'}. [BODY] holds the reply in the same encoding.`;
    }
    return BODIES[type.value] ?? (type.http ? undefined : 'Optional payload written after connecting.');
}

const choices = (values: string[]) => values.map((value) => ({ value, label: value }));

export default function Form({
    monitor,
    readOnly,
    heartbeatUrls,
    defaultProbes,
    types,
    placeholders,
    probes,
    channels,
    tags,
    methods,
    dnsTypes,
    ipFamilies,
    startTlsOptions,
    bodyEncodings,
}: {
    monitor: Monitor;
    readOnly: boolean;
    heartbeatUrls: Choice[];
    defaultProbes: string[];
    types: TypeInfo[];
    placeholders: Placeholders;
    probes: Choice[];
    channels: Choice[];
    tags: string[];
    methods: Choice[];
    dnsTypes: Choice[];
    ipFamilies: Choice[];
    startTlsOptions: Choice[];
    bodyEncodings: Choice[];
}) {
    const form = useResourceForm(
        '/admin/monitors',
        monitor.id,
        {
            ...monitor,
            method: monitor.method ?? 'GET',
            dns_query_type: monitor.dns_query_type ?? 'A',
            conditions: monitor.conditions.map((expression) => parse(expression, placeholders)),
            alert_policies: monitor.channel_ids.map(
                (id) =>
                    monitor.alert_policies.find((policy) => policy.channel_id === id) ??
                    defaultPolicy(id, types.find((candidate) => candidate.value === monitor.type) ?? types[0]),
            ),
        },
        (data) => ({
            ...data,
            heartbeat_grace_seconds: data.heartbeat_grace_seconds === '' ? 0 : data.heartbeat_grace_seconds,
            conditions: data.conditions.map(compose),
        }),
    );
    const { data, errors, bind, set, patch } = form;
    const type = types.find((candidate) => candidate.value === data.type) ?? types[0];
    const usesDomain = data.conditions.some((condition) => compose(condition).includes('[DOMAIN_EXPIRATION]'));
    const back = monitor.id
        ? { href: `/admin/monitors/${monitor.id}`, label: monitor.name }
        : { href: '/admin/monitors', label: 'Monitors' };

    const changeType = (value: string) => {
        const next = types.find((candidate) => candidate.value === value)!;
        patch({
            type: next.value,
            method: next.value === 'graphql' ? 'POST' : 'GET',
            conditions: next.conditions.map((expression) => parse(expression, placeholders)),
            probe_ids: data.probe_ids.length ? data.probe_ids : defaultProbes,
            target: next.outbound && !type.outbound ? '' : data.target,
            alert_policies: data.alert_policies.map((policy) =>
                Number(policy.failure_threshold) === type.failure_threshold &&
                Number(policy.success_threshold) === type.success_threshold
                    ? {
                          ...policy,
                          failure_threshold: next.failure_threshold,
                          success_threshold: next.success_threshold,
                      }
                    : policy,
            ),
        });
    };

    const setConditions = (conditions: Condition[]) => {
        const domain = conditions.some((condition) => compose(condition).includes('[DOMAIN_EXPIRATION]'));
        patch({
            conditions,
            ...(domain && Number(data.interval_seconds) < 300 ? { interval_seconds: 300 } : {}),
        });
    };

    const fresh = (placeholder: string): Condition => build('', placeholder, '', placeholders);
    const editPolicy = (index: number, change: Partial<AlertPolicy>) =>
        set(
            'alert_policies',
            data.alert_policies.map((policy, at) => (at === index ? { ...policy, ...change } : policy)),
        );

    const editCondition = (index: number, condition: Condition) =>
        setConditions(data.conditions.map((other, at) => (at === index ? condition : other)));
    const editHeader = (index: number, change: Partial<Header>) =>
        set(
            'request_headers',
            data.request_headers.map((header, at) => (at === index ? { ...header, ...change } : header)),
        );

    return (
        <AdminLayout
            narrow
            title={monitor.id ? `${readOnly ? 'Settings for' : 'Edit'} ${monitor.name}` : 'New monitor'}
            back={back}
            actions={monitor.id && !readOnly && <DeleteAction href={back.href} name={monitor.name} />}
        >
            {readOnly && <Notice>{API_MANAGED_NOTICE}</Notice>}
            {heartbeatUrls.length > 0 && (
                <Panel title="Heartbeat URLs">
                    <div className="flex flex-col gap-4">
                        {heartbeatUrls.map((url) => (
                            <CopyField key={url.label} label={url.label} value={url.value} />
                        ))}
                    </div>
                </Panel>
            )}
            <ResourceForm
                form={form}
                readOnly={readOnly}
                cancel={back.href}
                submitLabel={monitor.id ? 'Save changes' : 'Create monitor'}
            >
                <Panel title="Monitor">
                    <Grid>
                        <Input wide required label="Name" {...bind('name')} />
                        <Select label="Type" options={types} {...bind('type')} onChange={changeType} />
                        {type.outbound && (
                            <Input
                                required
                                mono
                                label={type.dns ? 'DNS server' : 'Target'}
                                placeholder={TARGETS[type.value]}
                                hint={
                                    type.database
                                        ? 'Connection URL. The probe logs in and runs a status query, or your own command.'
                                        : undefined
                                }
                                {...bind('target')}
                            />
                        )}
                        {type.dns && (
                            <>
                                <Input
                                    required
                                    label="Query name"
                                    placeholder="example.com"
                                    {...bind('dns_query_name')}
                                />
                                <Select label="Query type" options={dnsTypes} {...bind('dns_query_type')} />
                            </>
                        )}
                        {type.value === 'tls' && (
                            <Select
                                label="STARTTLS"
                                options={startTlsOptions}
                                hint="Automatic negotiates STARTTLS on ports 5432 (PostgreSQL), 25 and 587 (SMTP), 143 (IMAP), and 110 (POP3)."
                                {...bind('starttls')}
                            />
                        )}
                        {type.http && <Select label="Method" options={methods} {...bind('method')} />}
                        {type.outbound && <Select label="IP family" options={ipFamilies} {...bind('ip_family')} />}
                        {!type.outbound && (
                            <>
                                <div className="sm:self-end sm:pb-2">
                                    <Toggle
                                        label="Accept slug URL"
                                        hint="Anyone who can guess the slug can signal this monitor. The secret URL keeps working."
                                        {...bind('heartbeat_slug_enabled')}
                                        onChange={(on) =>
                                            patch({
                                                heartbeat_slug_enabled: on,
                                                heartbeat_slug: data.heartbeat_slug || slugify(data.name),
                                            })
                                        }
                                    />
                                </div>
                                {data.heartbeat_slug_enabled && (
                                    <Input
                                        wide
                                        required
                                        mono
                                        label="Slug"
                                        placeholder="nightly-backup"
                                        hint="Pings are accepted at /api/heartbeat/{slug}."
                                        {...bind('heartbeat_slug')}
                                    />
                                )}
                            </>
                        )}
                        <TagsInput wide label="Tags" suggestions={tags} {...bind('tags')} />
                        <Textarea
                            wide
                            rows={2}
                            label="Description"
                            hint="What this is, who owns it, and what to do when it fails."
                            {...bind('description')}
                        />
                    </Grid>
                </Panel>

                <Panel title="Schedule">
                    <Grid>
                        <Input
                            required
                            type="number"
                            min={10}
                            label="Interval (seconds)"
                            hint={
                                !type.outbound
                                    ? 'How often a heartbeat is expected. After /start, the job must finish within this interval.'
                                    : usesDomain
                                      ? 'Checks using [DOMAIN_EXPIRATION] need an interval of at least 300 seconds.'
                                      : undefined
                            }
                            {...bind('interval_seconds')}
                        />
                        {!type.outbound && (
                            <Input
                                type="number"
                                min={0}
                                max={31536000}
                                label="Grace period (seconds)"
                                hint="Extra time after the interval before a heartbeat counts as missed."
                                {...bind('heartbeat_grace_seconds')}
                            />
                        )}
                        {type.outbound && (
                            <Input
                                required
                                type="number"
                                min={1}
                                max={monitor.id ? Math.max(120, Number(monitor.timeout_seconds)) : 120}
                                label="Timeout (seconds)"
                                hint={
                                    Number(monitor.timeout_seconds) > 120
                                        ? 'Checks stop waiting after 120 seconds.'
                                        : undefined
                                }
                                {...bind('timeout_seconds')}
                            />
                        )}
                        <Input
                            required
                            type="number"
                            min={1}
                            max={3650}
                            label="Keep history (days)"
                            hint="For individual checks. Hourly totals are kept at least 90 days and daily totals at least a year."
                            {...bind('retention_days')}
                        />
                        <div className="flex flex-col gap-3 sm:col-span-2">
                            <Toggle label="Enabled" {...bind('enabled')} />
                            {type.http && (
                                <Toggle
                                    label="Follow redirects"
                                    hint="When off, [REDIRECT] is the Location header. When on, it is the final URL."
                                    {...bind('follow_redirects')}
                                />
                            )}
                            {type.tls && <Toggle label="Verify TLS certificate" {...bind('verify_tls')} />}
                        </div>
                        {type.proxy && (
                            <Input
                                wide
                                mono
                                label="Proxy URL"
                                placeholder="socks5h://127.0.0.1:1080"
                                hint="HTTP or SOCKS proxy. Leave blank to use the environment proxy for HTTP checks."
                                {...bind('proxy_url')}
                            />
                        )}
                    </Grid>
                </Panel>

                {(type.headers || type.body) && (
                    <Panel title="Request">
                        <div className="flex flex-col gap-5">
                            {type.headers && (
                                <fieldset className="flex flex-col gap-2">
                                    <legend className="mb-2 text-sm font-medium">Headers</legend>
                                    {data.request_headers.map((header, index) => (
                                        <div key={index} className="grid grid-cols-[2fr_3fr_auto] items-start gap-2">
                                            <Input
                                                required
                                                mono
                                                ariaLabel="Header name"
                                                placeholder="Name"
                                                value={header.name}
                                                error={errors[`request_headers.${index}.name`]}
                                                onChange={(name) => editHeader(index, { name })}
                                            />
                                            <SecretInput
                                                ariaLabel="Header value"
                                                placeholder="Value"
                                                value={header.value}
                                                onChange={(value) => editHeader(index, { value })}
                                            />
                                            <button
                                                type="button"
                                                className="nm-btn nm-btn-ghost"
                                                onClick={() =>
                                                    set(
                                                        'request_headers',
                                                        data.request_headers.filter((_, at) => at !== index),
                                                    )
                                                }
                                            >
                                                Remove
                                            </button>
                                        </div>
                                    ))}
                                    {!readOnly && (
                                        <button
                                            type="button"
                                            className="nm-btn nm-btn-ghost nm-btn-sm self-start"
                                            onClick={() =>
                                                set('request_headers', [
                                                    ...data.request_headers,
                                                    { name: '', value: '' },
                                                ])
                                            }
                                        >
                                            Add header
                                        </button>
                                    )}
                                </fieldset>
                            )}
                            {type.value === 'udp' && (
                                <div className="sm:w-64">
                                    <Select
                                        label="Payload encoding"
                                        options={bodyEncodings}
                                        {...bind('request_body_encoding')}
                                    />
                                </div>
                            )}
                            {type.body && (
                                <Textarea
                                    mono
                                    rows={4}
                                    label={type.database ? 'Command' : type.http ? 'Body' : 'Payload'}
                                    hint={payloadHint(type, data.request_body_encoding)}
                                    {...bind('request_body')}
                                />
                            )}
                        </div>
                    </Panel>
                )}

                {type.outbound && (
                    <Panel
                        title="Conditions"
                        description="Every condition must pass for the monitor to be healthy. Use pat(*text*) to match a substring, has() to check that a path exists, and len() to measure it."
                    >
                        <div className="flex flex-col gap-2">
                            {data.conditions.map((condition, index) => {
                                const error = errors[`conditions.${index}`];
                                return (
                                    <div key={index} className="flex flex-col gap-1.5">
                                        <div className="flex flex-wrap items-start gap-2">
                                            {condition.raw !== undefined ? (
                                                <div className="flex-1">
                                                    <Input
                                                        required
                                                        mono
                                                        ariaLabel="Condition"
                                                        placeholder="len([BODY].items) > 0"
                                                        value={condition.raw}
                                                        onChange={(raw) => editCondition(index, { raw })}
                                                    />
                                                </div>
                                            ) : (
                                                <>
                                                    <div className="w-24">
                                                        <Select
                                                            ariaLabel="Function"
                                                            options={FUNCTIONS}
                                                            value={condition.fn}
                                                            onChange={(fn) =>
                                                                editCondition(
                                                                    index,
                                                                    build(
                                                                        fn as ConditionFunction,
                                                                        fn && type.placeholders.includes('[BODY]')
                                                                            ? '[BODY]'
                                                                            : condition.placeholder,
                                                                        condition.path,
                                                                        placeholders,
                                                                    ),
                                                                )
                                                            }
                                                        />
                                                    </div>
                                                    <div className="w-56 max-w-full">
                                                        <Select
                                                            ariaLabel="Placeholder"
                                                            options={choices([
                                                                ...new Set([
                                                                    ...type.placeholders,
                                                                    condition.placeholder,
                                                                ]),
                                                            ])}
                                                            value={condition.placeholder}
                                                            onChange={(value) =>
                                                                editCondition(
                                                                    index,
                                                                    build(
                                                                        condition.fn,
                                                                        value,
                                                                        condition.path,
                                                                        placeholders,
                                                                    ),
                                                                )
                                                            }
                                                        />
                                                    </div>
                                                    {condition.placeholder === '[BODY]' && (
                                                        <div className="w-32">
                                                            <Input
                                                                mono
                                                                ariaLabel="JSON path"
                                                                placeholder=".status"
                                                                value={condition.path}
                                                                onChange={(path) =>
                                                                    editCondition(index, { ...condition, path })
                                                                }
                                                            />
                                                        </div>
                                                    )}
                                                    <div className="w-24">
                                                        <Select
                                                            ariaLabel="Comparator"
                                                            options={choices([
                                                                ...new Set([
                                                                    ...comparators(condition, placeholders),
                                                                    condition.comparator,
                                                                ]),
                                                            ])}
                                                            value={condition.comparator}
                                                            onChange={(comparator) =>
                                                                editCondition(index, { ...condition, comparator })
                                                            }
                                                        />
                                                    </div>
                                                    <div className="min-w-24 flex-1">
                                                        <Input
                                                            required
                                                            mono
                                                            ariaLabel="Value"
                                                            value={condition.value}
                                                            onChange={(value) =>
                                                                editCondition(index, { ...condition, value })
                                                            }
                                                        />
                                                    </div>
                                                </>
                                            )}
                                            {!readOnly &&
                                                (condition.raw === undefined ||
                                                    parse(condition.raw, placeholders).raw === undefined) && (
                                                    <button
                                                        type="button"
                                                        className="nm-btn nm-btn-ghost"
                                                        title={
                                                            condition.raw === undefined
                                                                ? 'Edit this condition as text'
                                                                : 'Edit this condition with the builder'
                                                        }
                                                        onClick={() =>
                                                            editCondition(
                                                                index,
                                                                condition.raw === undefined
                                                                    ? { raw: compose(condition) }
                                                                    : parse(condition.raw, placeholders),
                                                            )
                                                        }
                                                    >
                                                        {condition.raw === undefined ? 'Text' : 'Builder'}
                                                    </button>
                                                )}
                                            <button
                                                type="button"
                                                className="nm-btn nm-btn-ghost"
                                                onClick={() =>
                                                    setConditions(data.conditions.filter((_, at) => at !== index))
                                                }
                                            >
                                                Remove
                                            </button>
                                        </div>
                                        {error && <span className="nm-error">{error}</span>}
                                    </div>
                                );
                            })}
                            {data.conditions.length === 0 && (
                                <p className="nm-muted text-sm">
                                    Saving without conditions uses the defaults: {type.conditions.join(', ')}
                                </p>
                            )}
                            {!readOnly && (
                                <div className="flex flex-wrap gap-2">
                                    <button
                                        type="button"
                                        className="nm-btn nm-btn-ghost nm-btn-sm"
                                        onClick={() => setConditions([...data.conditions, fresh(type.placeholders[0])])}
                                    >
                                        Add condition
                                    </button>
                                    <button
                                        type="button"
                                        className="nm-btn nm-btn-ghost nm-btn-sm"
                                        onClick={() => setConditions([...data.conditions, { raw: '' }])}
                                    >
                                        Add text condition
                                    </button>
                                </div>
                            )}
                        </div>
                    </Panel>
                )}

                <Panel title="Routing">
                    <Grid>
                        {type.outbound && (
                            <MultiSelect
                                label="Probes"
                                options={probes}
                                hint="With none selected, the default probes are used."
                                {...bind('probe_ids')}
                            />
                        )}
                        <MultiSelect
                            label="Notification channels"
                            options={channels}
                            empty={
                                <Link href="/admin/settings/channels/create" className="underline">
                                    Create a notification channel
                                </Link>
                            }
                            {...bind('channel_ids')}
                            onChange={(ids) =>
                                patch({
                                    channel_ids: ids,
                                    alert_policies: ids.map(
                                        (id) =>
                                            data.alert_policies.find((policy) => policy.channel_id === id) ??
                                            defaultPolicy(id, type),
                                    ),
                                })
                            }
                        />
                    </Grid>
                </Panel>

                {data.alert_policies.length > 0 && (
                    <Panel
                        title="Alerting"
                        description="When each channel hears about this monitor. Thresholds count consecutive checks."
                    >
                        <div className="flex flex-col gap-6">
                            {data.alert_policies.map((policy, index) => {
                                const error = (field: string) => errors[`alert_policies.${index}.${field}`];
                                return (
                                    <fieldset
                                        key={policy.channel_id}
                                        className="flex min-w-0 flex-col gap-3 border-t border-nm-celadon/15 pt-4 first:border-0 first:pt-0"
                                    >
                                        <legend className="float-left text-sm font-semibold">
                                            {channels.find((channel) => channel.value === policy.channel_id)?.label}
                                        </legend>
                                        <div className="grid gap-4 sm:grid-cols-3">
                                            <Input
                                                required
                                                type="number"
                                                min={1}
                                                max={1000}
                                                label="Failures before alert"
                                                value={policy.failure_threshold}
                                                error={error('failure_threshold')}
                                                onChange={(failure_threshold) =>
                                                    editPolicy(index, { failure_threshold })
                                                }
                                            />
                                            <Input
                                                required
                                                type="number"
                                                min={1}
                                                max={1000}
                                                label="Successes before recovery"
                                                value={policy.success_threshold}
                                                error={error('success_threshold')}
                                                onChange={(success_threshold) =>
                                                    editPolicy(index, { success_threshold })
                                                }
                                            />
                                            <Input
                                                type="number"
                                                min={0}
                                                max={31536000}
                                                label="Remind every (seconds)"
                                                placeholder="Off"
                                                hint="Leave empty for no reminders."
                                                value={policy.reminder_interval_seconds}
                                                error={error('reminder_interval_seconds')}
                                                onChange={(reminder_interval_seconds) =>
                                                    editPolicy(index, { reminder_interval_seconds })
                                                }
                                            />
                                        </div>
                                        <Toggle
                                            label="Notify on recovery"
                                            value={policy.send_on_resolved}
                                            onChange={(send_on_resolved) => editPolicy(index, { send_on_resolved })}
                                        />
                                    </fieldset>
                                );
                            })}
                        </div>
                    </Panel>
                )}
            </ResourceForm>
        </AdminLayout>
    );
}
