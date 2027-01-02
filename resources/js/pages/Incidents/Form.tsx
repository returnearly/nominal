import { Link } from '@inertiajs/react';

import { DateTimeInput, Grid, Input, MultiSelect, ResourceForm, Select, Textarea } from '@/components/form';
import { DeleteAction, Notice, Panel } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import type { Choice } from '@/types';

type Update = { id: string | null; status: string; message: string; posted_at: string | null };

type Incident = {
    id: string | null;
    status_page_id: string | null;
    title: string;
    status: string;
    impact: string;
    started_at: string | null;
    resolved_at: string | null;
    monitor_ids: string[];
    updates: Update[];
};

export default function Form({
    incident,
    pages,
    statuses,
    impacts,
}: {
    incident: Incident;
    pages: (Choice & { monitors: Choice[] })[];
    statuses: Choice[];
    impacts: Choice[];
}) {
    const form = useResourceForm('/admin/incidents', incident.id, {
        ...incident,
        status_page_id: incident.status_page_id ?? (pages.length === 1 ? pages[0].value : null),
    });
    const { data, errors, bind, set, patch } = form;
    const page = pages.find((candidate) => candidate.value === data.status_page_id);
    const edit = (index: number, change: Partial<Update>) =>
        set(
            'updates',
            data.updates.map((update, at) => (at === index ? { ...update, ...change } : update)),
        );

    return (
        <AdminLayout
            narrow
            title={incident.id ? `Edit ${incident.title}` : 'New incident'}
            back={{ href: '/admin/incidents', label: 'Incidents' }}
            actions={incident.id && <DeleteAction href={`/admin/incidents/${incident.id}`} name={incident.title} />}
        >
            {pages.length === 0 && (
                <Notice tone="warning">
                    Incidents belong to a status page.{' '}
                    <Link href="/admin/status-pages/create" className="underline">
                        Create a status page
                    </Link>{' '}
                    first.
                </Notice>
            )}
            <ResourceForm
                form={form}
                cancel="/admin/incidents"
                submitLabel={incident.id ? 'Save changes' : 'Create incident'}
            >
                <Panel title="Incident">
                    <Grid>
                        <Input wide required label="Title" {...bind('title')} />
                        <Select
                            wide
                            required
                            label="Status page"
                            placeholder="Choose a status page"
                            options={pages}
                            {...bind('status_page_id')}
                            onChange={(status_page_id) => patch({ status_page_id, monitor_ids: [] })}
                        />
                        <Select
                            label="Status"
                            options={statuses}
                            {...bind('status')}
                            onChange={(status) =>
                                patch({
                                    status,
                                    updates: data.updates.map((update) =>
                                        !incident.id && data.updates.length === 1 ? { ...update, status } : update,
                                    ),
                                })
                            }
                        />
                        <Select label="Impact" options={impacts} {...bind('impact')} />
                        <DateTimeInput required label="Started at" {...bind('started_at')} />
                        <DateTimeInput label="Resolved at" {...bind('resolved_at')} />
                        <MultiSelect
                            wide
                            label="Affected monitors"
                            options={page?.monitors ?? []}
                            empty={page ? 'This status page lists no monitors.' : 'Choose a status page first.'}
                            {...bind('monitor_ids')}
                        />
                    </Grid>
                </Panel>
                <Panel title="Updates" description="Shown on the status page as the incident timeline.">
                    <div className="flex flex-col gap-4">
                        {data.updates.map((update, index) => (
                            <div
                                key={update.id ?? `new-${index}`}
                                className="rounded-lg border border-nm-celadon/12 p-4"
                            >
                                <Grid>
                                    <Select
                                        label="Status"
                                        options={statuses}
                                        value={update.status}
                                        onChange={(status) => edit(index, { status })}
                                    />
                                    <DateTimeInput
                                        required
                                        label="Posted at"
                                        value={update.posted_at}
                                        error={errors[`updates.${index}.posted_at`]}
                                        onChange={(posted_at) => edit(index, { posted_at })}
                                    />
                                    <Textarea
                                        wide
                                        required
                                        label="Message"
                                        value={update.message}
                                        error={errors[`updates.${index}.message`]}
                                        onChange={(message) => edit(index, { message })}
                                    />
                                    <button
                                        type="button"
                                        className="nm-btn nm-btn-ghost nm-btn-sm justify-self-start"
                                        onClick={() =>
                                            set(
                                                'updates',
                                                data.updates.filter((_, at) => at !== index),
                                            )
                                        }
                                    >
                                        Remove update
                                    </button>
                                </Grid>
                            </div>
                        ))}
                        <button
                            type="button"
                            className="nm-btn nm-btn-ghost nm-btn-sm self-start"
                            onClick={() =>
                                set('updates', [
                                    ...data.updates,
                                    { id: null, status: data.status, message: '', posted_at: new Date().toISOString() },
                                ])
                            }
                        >
                            Add update
                        </button>
                    </div>
                </Panel>
            </ResourceForm>
        </AdminLayout>
    );
}
