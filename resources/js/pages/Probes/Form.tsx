import { Grid, Input, ResourceForm, Toggle } from '@/components/form';
import { DeleteAction, Panel } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import { slugify } from '@/lib/format';

type Probe = { id: string; name: string; slug: string; queue: string; enabled: boolean; is_default: boolean };

export default function Form({ probe }: { probe: Probe | null }) {
    const form = useResourceForm('/admin/settings/probes', probe?.id, {
        name: probe?.name ?? '',
        slug: probe?.slug ?? '',
        queue: probe?.queue ?? '',
        enabled: probe?.enabled ?? true,
        is_default: probe?.is_default ?? false,
        apply_to_existing_monitors: false,
    });
    const { data, bind, patch } = form;
    const suggest = (slug: string) =>
        !probe && (data.queue === '' || data.queue === `checks.${data.slug}`)
            ? { slug, queue: slug ? `checks.${slug}` : '' }
            : { slug };

    return (
        <AdminLayout
            narrow
            title={probe ? `Edit ${probe.name}` : 'New probe'}
            back={{ href: '/admin/settings/probes', label: 'Probes' }}
            actions={probe && <DeleteAction href={`/admin/settings/probes/${probe.id}`} name={probe.name} />}
        >
            <ResourceForm
                form={form}
                cancel="/admin/settings/probes"
                submitLabel={probe ? 'Save changes' : 'Create probe'}
            >
                <Panel>
                    <Grid>
                        <Input
                            wide
                            required
                            label="Name"
                            {...bind('name')}
                            onChange={(name) =>
                                patch(
                                    !probe && data.slug === slugify(data.name)
                                        ? { name, ...suggest(slugify(name)) }
                                        : { name },
                                )
                            }
                        />
                        <Input required mono label="Slug" {...bind('slug')} onChange={(slug) => patch(suggest(slug))} />
                        <Input
                            required
                            mono
                            label="Queue"
                            placeholder="checks.us-east"
                            hint="The queue this probe's worker listens to."
                            {...bind('queue')}
                        />
                        <Toggle wide label="Enabled" {...bind('enabled')} />
                        <Toggle
                            wide
                            label="Default probe"
                            hint="Added automatically to new monitors."
                            {...bind('is_default')}
                        />
                        {data.is_default && (
                            <Toggle
                                wide
                                label="Apply to all existing monitors"
                                hint="Attaches this probe to every monitor that uses probes."
                                {...bind('apply_to_existing_monitors')}
                            />
                        )}
                    </Grid>
                </Panel>
            </ResourceForm>
        </AdminLayout>
    );
}
