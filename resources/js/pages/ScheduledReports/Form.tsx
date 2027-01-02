import { Grid, Input, MultiSelect, ResourceForm, Select, TagsInput, Toggle } from '@/components/form';
import { DeleteAction, Panel } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import type { Choice } from '@/types';

type Report = {
    id: string | null;
    name: string;
    enabled: boolean;
    type: string;
    cadence: string;
    send_time: string;
    weekday: number | string;
    day_of_month: number | string;
    scope: string;
    tags: string[];
    recipients: string[];
    monitor_ids: string[];
};

const WEEKDAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'].map((label, index) => ({
    value: String(index + 1),
    label,
}));
const DAYS = Array.from({ length: 28 }, (_, index) => ({ value: String(index + 1), label: String(index + 1) }));

export default function Form({
    report,
    monitors,
    tags,
    types,
    cadences,
    scopes,
}: {
    report: Report;
    monitors: Choice[];
    tags: string[];
    types: Choice[];
    cadences: Choice[];
    scopes: Choice[];
}) {
    const form = useResourceForm('/admin/scheduled-reports', report.id, report);
    const { data, bind } = form;

    return (
        <AdminLayout
            narrow
            title={report.id ? `Edit ${report.name}` : 'New report'}
            back={{ href: '/admin/scheduled-reports', label: 'Reports' }}
            actions={report.id && <DeleteAction href={`/admin/scheduled-reports/${report.id}`} name={report.name} />}
        >
            <ResourceForm
                form={form}
                cancel="/admin/scheduled-reports"
                submitLabel={report.id ? 'Save changes' : 'Create report'}
            >
                <Panel title="Report">
                    <Grid>
                        <Input required label="Name" {...bind('name')} />
                        <Select label="Type" options={types} {...bind('type')} />
                        <TagsInput
                            wide
                            label="Recipients"
                            placeholder="ops@example.com"
                            hint="Press Enter after each address."
                            {...bind('recipients')}
                        />
                        <Toggle label="Enabled" {...bind('enabled')} />
                    </Grid>
                </Panel>
                <Panel title="When to send">
                    <Grid>
                        <Select label="Cadence" options={cadences} {...bind('cadence')} />
                        <Input required type="time" label="Send time" hint="Times are in UTC." {...bind('send_time')} />
                        {data.cadence === 'weekly' && (
                            <Select label="Weekday" options={WEEKDAYS} {...bind('weekday')} />
                        )}
                        {data.cadence === 'monthly' && (
                            <Select
                                label="Day of month"
                                options={DAYS}
                                hint="Limited to 28 so every month has this day."
                                {...bind('day_of_month')}
                            />
                        )}
                    </Grid>
                </Panel>
                <Panel title="Monitors">
                    <Grid>
                        <Select label="Scope" options={scopes} {...bind('scope')} />
                        {data.scope === 'monitors' && (
                            <MultiSelect wide label="Monitors" options={monitors} {...bind('monitor_ids')} />
                        )}
                        {data.scope === 'tags' && (
                            <TagsInput
                                wide
                                label="Tags"
                                suggestions={tags}
                                hint="A monitor is included when it has any of these tags."
                                {...bind('tags')}
                            />
                        )}
                    </Grid>
                </Panel>
            </ResourceForm>
        </AdminLayout>
    );
}
