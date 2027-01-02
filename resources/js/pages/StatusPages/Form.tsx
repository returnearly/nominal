import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { Grid, Input, ResourceForm, Select, Textarea, Toggle } from '@/components/form';
import { IncidentTable } from '@/components/incidents';
import { DeleteAction, Panel } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useResourceForm } from '@/lib/form';
import { slugify } from '@/lib/format';
import type { Choice, IncidentRow } from '@/types';

type Listing = { monitor_id: string; public_name: string | null };

type Page = {
    id: string | null;
    name: string;
    slug: string;
    custom_domain: string | null;
    headline: string | null;
    description: string | null;
    logo_url: string | null;
    favicon_url: string | null;
    footer_text: string | null;
    custom_css: string | null;
    theme: string;
    published: boolean;
    show_targets: boolean;
    show_check_details: boolean;
    show_tags: boolean;
    show_maintenance_details: boolean;
    password_protected: boolean;
    refresh_seconds: number | string;
    listings: Listing[];
};

export default function Form({
    page,
    path,
    incidents,
    monitors,
    themes,
}: {
    page: Page;
    path: string | null;
    incidents: IncidentRow[];
    monitors: Choice[];
    themes: Choice[];
}) {
    const form = useResourceForm('/admin/status-pages', page.id, { ...page, password: '' });
    const { data, errors, bind, set, patch } = form;
    const [slugEdited, setSlugEdited] = useState(Boolean(page.id));
    const available = monitors.filter((monitor) => !data.listings.some((l) => l.monitor_id === monitor.value));

    const edit = (index: number, change: Partial<Listing>) =>
        set(
            'listings',
            data.listings.map((listing, at) => (at === index ? { ...listing, ...change } : listing)),
        );
    const move = (index: number, by: number) => {
        const listings = [...data.listings];
        listings.splice(index + by, 0, ...listings.splice(index, 1));
        set('listings', listings);
    };

    return (
        <AdminLayout
            narrow
            title={page.id ? `Edit ${page.name}` : 'New status page'}
            back={{ href: '/admin/status-pages', label: 'Status pages' }}
            actions={
                page.id && (
                    <>
                        {path && (
                            <a href={path} target="_blank" rel="noreferrer" className="nm-btn nm-btn-ghost">
                                View page
                            </a>
                        )}
                        <DeleteAction href={`/admin/status-pages/${page.id}`} name={page.name} />
                    </>
                )
            }
        >
            <ResourceForm
                form={form}
                cancel="/admin/status-pages"
                submitLabel={page.id ? 'Save changes' : 'Create status page'}
            >
                <Panel title="Page">
                    <Grid>
                        <Input
                            required
                            label="Name"
                            {...bind('name')}
                            onChange={(name) => patch(slugEdited ? { name } : { name, slug: slugify(name) })}
                        />
                        <Input
                            required
                            mono
                            label="Slug"
                            hint={`Served at /status/${data.slug || 'slug'}`}
                            {...bind('slug')}
                            onChange={(slug) => {
                                setSlugEdited(true);
                                set('slug', slug);
                            }}
                        />
                        <Input wide label="Headline" {...bind('headline')} />
                        <Textarea wide label="Description" {...bind('description')} />
                        <Toggle label="Published" {...bind('published')} />
                        <Toggle
                            label="Show monitor targets"
                            hint="Off by default so internal URLs stay private."
                            {...bind('show_targets')}
                        />
                        <Toggle
                            label="Show check details"
                            hint="Adds error messages, probe names, and conditions to check tooltips."
                            {...bind('show_check_details')}
                        />
                        <Toggle
                            label="Show monitor tags"
                            hint="Lists each monitor's tags and groups monitors by their first tag."
                            {...bind('show_tags')}
                        />
                        <Toggle
                            label="Show maintenance details"
                            hint="Shows the title and message of maintenance windows. Otherwise only their times appear."
                            {...bind('show_maintenance_details')}
                        />
                        <Input
                            required
                            type="number"
                            min={0}
                            max={86400}
                            label="Refresh interval (seconds)"
                            hint="Use 0 to disable auto-refresh."
                            {...bind('refresh_seconds')}
                        />
                    </Grid>
                </Panel>

                <Panel title="Monitors" description="Listed on the page in this order.">
                    <div className="flex flex-col gap-2">
                        {errors.listings && <span className="nm-error">{errors.listings}</span>}
                        {data.listings.map((listing, index) => (
                            <div key={index} className="flex flex-wrap items-start gap-2">
                                <div className="min-w-40 flex-1">
                                    <Select
                                        required
                                        ariaLabel="Monitor"
                                        options={monitors.filter(
                                            (m) => m.value === listing.monitor_id || available.includes(m),
                                        )}
                                        value={listing.monitor_id}
                                        error={errors[`listings.${index}.monitor_id`]}
                                        onChange={(monitor_id) => edit(index, { monitor_id })}
                                    />
                                </div>
                                <div className="min-w-40 flex-1">
                                    <Input
                                        ariaLabel="Public name"
                                        placeholder="Public name (optional)"
                                        value={listing.public_name}
                                        error={errors[`listings.${index}.public_name`]}
                                        onChange={(public_name) => edit(index, { public_name })}
                                    />
                                </div>
                                <button
                                    type="button"
                                    aria-label="Move up"
                                    className="nm-btn nm-btn-ghost"
                                    disabled={index === 0}
                                    onClick={() => move(index, -1)}
                                >
                                    ↑
                                </button>
                                <button
                                    type="button"
                                    aria-label="Move down"
                                    className="nm-btn nm-btn-ghost"
                                    disabled={index === data.listings.length - 1}
                                    onClick={() => move(index, 1)}
                                >
                                    ↓
                                </button>
                                <button
                                    type="button"
                                    className="nm-btn nm-btn-ghost"
                                    onClick={() =>
                                        set(
                                            'listings',
                                            data.listings.filter((_, at) => at !== index),
                                        )
                                    }
                                >
                                    Remove
                                </button>
                            </div>
                        ))}
                        {available.length > 0 ? (
                            <div className="flex gap-2">
                                <button
                                    type="button"
                                    className="nm-btn nm-btn-ghost nm-btn-sm"
                                    onClick={() =>
                                        set('listings', [
                                            ...data.listings,
                                            { monitor_id: available[0].value, public_name: '' },
                                        ])
                                    }
                                >
                                    Add monitor
                                </button>
                                {available.length > 1 && (
                                    <button
                                        type="button"
                                        className="nm-btn nm-btn-ghost nm-btn-sm"
                                        onClick={() =>
                                            set('listings', [
                                                ...data.listings,
                                                ...available.map((m) => ({ monitor_id: m.value, public_name: '' })),
                                            ])
                                        }
                                    >
                                        Add all
                                    </button>
                                )}
                            </div>
                        ) : (
                            monitors.length === 0 && <p className="nm-muted text-sm">Create a monitor first.</p>
                        )}
                    </div>
                </Panel>

                <Panel title="Access">
                    <Grid>
                        <Input
                            wide
                            label="Custom domain"
                            placeholder="status.example.com"
                            hint="Point this hostname at Nominal with a CNAME. It serves only this status page."
                            {...bind('custom_domain')}
                        />
                        <Toggle wide label="Password protect" {...bind('password_protected')} />
                        {data.password_protected && (
                            <Input
                                type="password"
                                autoComplete="new-password"
                                required={!page.password_protected}
                                label="Password"
                                hint={page.password_protected ? 'Leave blank to keep the current password.' : undefined}
                                {...bind('password')}
                            />
                        )}
                    </Grid>
                </Panel>

                <Panel title="Branding">
                    <Grid>
                        <Select label="Theme" options={themes} {...bind('theme')} />
                        <Input label="Footer text" {...bind('footer_text')} />
                        <Input label="Logo URL" {...bind('logo_url')} />
                        <Input label="Favicon URL" {...bind('favicon_url')} />
                        <Textarea wide mono rows={5} label="Custom CSS" {...bind('custom_css')} />
                    </Grid>
                </Panel>
            </ResourceForm>

            {page.id && (
                <div className="flex flex-col gap-3">
                    <div className="flex items-center justify-between">
                        <h2 className="font-semibold">Incidents</h2>
                        <Link
                            href={`/admin/incidents/create?status_page_id=${page.id}`}
                            className="nm-btn nm-btn-ghost nm-btn-sm"
                        >
                            New incident
                        </Link>
                    </div>
                    <IncidentTable incidents={incidents} />
                </div>
            )}
        </AdminLayout>
    );
}
