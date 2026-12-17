import { Form } from '@inertiajs/react';
import { Field } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';

interface SiteSettings {
    title: string;
    tagline: string;
    base_url: string;
    language: string;
    theme: string;
    posts_per_page: number;
    front_page_id: number | null;
    post_permalink: string;
}

export default function Settings({
    settings,
    pages,
}: {
    settings: SiteSettings;
    pages: { id: number; title: string }[];
}) {
    return (
        <AdminLayout title="Settings">
            <Form
                action="/admin/settings"
                method="put"
                options={{ preserveScroll: true }}
                className="card flex max-w-2xl flex-col gap-5 p-6"
            >
                {({ errors, processing }) => (
                    <>
                        <div className="grid gap-5 sm:grid-cols-2">
                            <Field label="Site title" error={errors.title}>
                                <input name="title" defaultValue={settings.title} required className="input" />
                            </Field>
                            <Field label="Tagline" error={errors.tagline}>
                                <input name="tagline" defaultValue={settings.tagline} className="input" />
                            </Field>
                            <Field
                                label="Public URL"
                                error={errors.base_url}
                                hint="Where the static site is served, e.g. your S3/CloudFront domain."
                            >
                                <input
                                    name="base_url"
                                    type="url"
                                    defaultValue={settings.base_url}
                                    required
                                    className="input"
                                />
                            </Field>
                            <Field label="Language" error={errors.language}>
                                <input name="language" defaultValue={settings.language} required className="input" />
                            </Field>
                            <Field label="Theme" error={errors.theme}>
                                <input name="theme" defaultValue={settings.theme} required className="input" />
                            </Field>
                            <Field label="Posts per page" error={errors.posts_per_page}>
                                <input
                                    name="posts_per_page"
                                    type="number"
                                    min={1}
                                    max={100}
                                    defaultValue={settings.posts_per_page}
                                    required
                                    className="input"
                                />
                            </Field>
                            <Field
                                label="Front page"
                                error={errors.front_page_id}
                                hint="Show a page at / instead of the latest posts."
                            >
                                <select
                                    name="front_page_id"
                                    defaultValue={settings.front_page_id ?? ''}
                                    className="input"
                                >
                                    <option value="">Latest posts</option>
                                    {pages.map((page) => (
                                        <option key={page.id} value={page.id}>
                                            {page.title}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                            <Field
                                label="Post permalink"
                                error={errors.post_permalink}
                                hint="Supports {year}, {month}, {day} and {slug}."
                            >
                                <input
                                    name="post_permalink"
                                    defaultValue={settings.post_permalink}
                                    required
                                    className="input font-mono"
                                />
                            </Field>
                        </div>
                        <div>
                            <button type="submit" disabled={processing} className="btn-primary">
                                Save settings
                            </button>
                        </div>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}
