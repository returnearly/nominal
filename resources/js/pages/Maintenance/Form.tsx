import { DateTimeInput, Grid, Input, MultiSelect, ResourceForm, Textarea, Toggle } from '@/components/form';
import { Action, DeleteAction, Panel } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import type { Choice } from '@/types';

type Window = {
    id: string | null;
    title: string;
    message: string | null;
    starts_at: string | null;
    ends_at: string | null;
    applies_to_all: boolean;
    monitor_ids: string[];
    phase: string | null;
};

export default function Form({ window, monitors }: { window: Window; monitors: Choice[] }) {
    const form = useResourceForm('/admin/maintenance', window.id, window);
    const { bind } = form;

    return (
        <AdminLayout
            narrow
            title={window.id ? `Edit ${window.title}` : 'New maintenance window'}
            back={{ href: '/admin/maintenance', label: 'Maintenance' }}
            actions={
                window.id && (
                    <>
                        <Action
                            href={`/admin/maintenance/${window.id}/end`}
                            label={window.phase === 'scheduled' ? 'Cancel window' : 'End now'}
                            confirm={{
                                title: `Stop ${window.title}?`,
                                body: 'The window stays in the list for reference.',
                            }}
                        />
                        <DeleteAction href={`/admin/maintenance/${window.id}`} name={window.title} />
                    </>
                )
            }
        >
            <ResourceForm
                form={form}
                cancel="/admin/maintenance"
                submitLabel={window.id ? 'Save changes' : 'Create window'}
            >
                <Panel>
                    <Grid>
                        <Input wide required label="Title" {...bind('title')} />
                        <DateTimeInput required label="Starts at" {...bind('starts_at')} />
                        <DateTimeInput
                            label="Ends at"
                            hint="Leave empty to keep maintenance on until you end it."
                            {...bind('ends_at')}
                        />
                        <Textarea wide label="Message" {...bind('message')} />
                        <Toggle wide label="All monitors" {...bind('applies_to_all')} />
                        {!form.data.applies_to_all && (
                            <MultiSelect wide label="Monitors" options={monitors} {...bind('monitor_ids')} />
                        )}
                    </Grid>
                </Panel>
            </ResourceForm>
        </AdminLayout>
    );
}
