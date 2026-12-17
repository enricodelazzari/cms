import { Link, router, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';
import { Field } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { cx, fromLocalInput, toLocalInput } from '@/lib';
import type { Post, PostKind, PostStatus, PostSummary, Term } from '@/types';

interface Props {
    kind: PostKind;
    post: Post | null;
    term_ids: number[];
    permalink: string | null;
    terms: Term[];
    parents: PostSummary[];
}

export default function Edit({ kind, post, term_ids, permalink, terms, parents }: Props) {
    const base = kind === 'post' ? '/admin/posts' : '/admin/pages';
    const label = kind === 'post' ? 'post' : 'page';
    const [tab, setTab] = useState<'write' | 'preview'>('write');

    const form = useForm({
        title: post?.title ?? '',
        slug: post?.slug ?? '',
        excerpt: post?.excerpt ?? '',
        content: post?.content ?? '',
        status: (post?.status ?? 'draft') as PostStatus,
        published_at: toLocalInput(post?.published_at),
        parent_id: post?.parent_id?.toString() ?? '',
        menu_order: post?.menu_order ?? 0,
        template: post?.template ?? '',
        featured_media_id: post?.featured_media_id?.toString() ?? '',
        term_ids,
        new_tags: '',
        meta: {
            seo_title: post?.meta?.seo_title ?? '',
            seo_description: post?.meta?.seo_description ?? '',
            og_image: post?.meta?.og_image ?? '',
            canonical_url: post?.meta?.canonical_url ?? '',
            noindex: post?.meta?.noindex ?? false,
        },
    });
    const errors = form.errors as Record<string, string | undefined>;

    form.transform((data) => ({
        ...data,
        published_at: fromLocalInput(data.published_at),
        parent_id: data.parent_id ? Number(data.parent_id) : null,
        featured_media_id: data.featured_media_id ? Number(data.featured_media_id) : null,
        menu_order: Number(data.menu_order) || 0,
        new_tags: data.new_tags
            .split(',')
            .map((tag) => tag.trim())
            .filter(Boolean),
    }));

    function submit(event: FormEvent) {
        event.preventDefault();
        if (post) {
            form.put(`${base}/${post.id}`, { preserveScroll: true, onSuccess: () => form.setData('new_tags', '') });
        } else {
            form.post(base);
        }
    }

    function destroy() {
        if (post && confirm(`Delete this ${label}? This cannot be undone.`)) {
            router.delete(`${base}/${post.id}`);
        }
    }

    function toggleTerm(id: number) {
        form.setData(
            'term_ids',
            form.data.term_ids.includes(id)
                ? form.data.term_ids.filter((other) => other !== id)
                : [...form.data.term_ids, id],
        );
    }

    function setMeta<K extends keyof typeof form.data.meta>(key: K, value: (typeof form.data.meta)[K]) {
        form.setData('meta', { ...form.data.meta, [key]: value });
    }

    const categories = terms.filter((term) => term.taxonomy === 'category');
    const tags = terms.filter((term) => term.taxonomy === 'tag');

    return (
        <AdminLayout
            title={post ? `Edit ${label}` : `New ${label}`}
            actions={
                <Link href={base} className="btn-secondary">
                    Back to {label}s
                </Link>
            }
        >
            <form onSubmit={submit} className="grid gap-6 xl:grid-cols-[1fr_20rem]">
                <div className="flex min-w-0 flex-col gap-5">
                    <div className="card flex flex-col gap-4 p-5">
                        <Field label="Title" error={errors.title}>
                            <input
                                value={form.data.title}
                                onChange={(event) => form.setData('title', event.target.value)}
                                className="input text-base"
                                required
                            />
                        </Field>
                        <Field
                            label="Slug"
                            error={errors.slug}
                            hint={
                                permalink ? (
                                    <>
                                        Permalink: <code>{permalink}</code>
                                    </>
                                ) : (
                                    'Leave empty to generate it from the title.'
                                )
                            }
                        >
                            <input
                                value={form.data.slug}
                                onChange={(event) => form.setData('slug', event.target.value)}
                                className="input font-mono"
                            />
                        </Field>
                        <Field label="Excerpt" error={errors.excerpt}>
                            <textarea
                                value={form.data.excerpt}
                                onChange={(event) => form.setData('excerpt', event.target.value)}
                                rows={2}
                                className="input"
                            />
                        </Field>
                    </div>

                    <div className="card flex flex-col">
                        <div className="flex gap-1 border-b border-zinc-200 px-3 pt-2 text-sm dark:border-zinc-800">
                            {(['write', 'preview'] as const).map((name) => (
                                <button
                                    key={name}
                                    type="button"
                                    onClick={() => setTab(name)}
                                    className={cx(
                                        '-mb-px border-b-2 px-3 py-2 font-medium capitalize',
                                        tab === name
                                            ? 'border-indigo-600 text-indigo-700 dark:text-indigo-300'
                                            : 'border-transparent text-zinc-500 hover:text-zinc-900 dark:hover:text-zinc-100',
                                    )}
                                >
                                    {name}
                                </button>
                            ))}
                        </div>
                        {tab === 'write' ? (
                            <div className="flex flex-col gap-1 p-3">
                                <textarea
                                    value={form.data.content}
                                    onChange={(event) => form.setData('content', event.target.value)}
                                    rows={24}
                                    placeholder="Write in Markdown…"
                                    className="input font-mono leading-relaxed"
                                />
                                {errors.content && <span className="text-xs text-red-600">{errors.content}</span>}
                            </div>
                        ) : post ? (
                            <div className="flex flex-col gap-2 p-3">
                                {form.isDirty && (
                                    <p className="text-xs text-amber-600">
                                        The preview shows the last saved version. Save to refresh it.
                                    </p>
                                )}
                                <iframe
                                    key={post.updated_at}
                                    src={`/admin/posts/${post.id}/preview`}
                                    title="Preview"
                                    className="h-[36rem] w-full rounded-md border border-zinc-200 bg-white dark:border-zinc-800"
                                />
                            </div>
                        ) : (
                            <p className="p-6 text-sm text-zinc-500">
                                Save the {label} once to see the themed preview.
                            </p>
                        )}
                    </div>

                    <div className="card flex flex-col gap-4 p-5">
                        <h2 className="font-semibold">SEO</h2>
                        <div className="grid gap-4 md:grid-cols-2">
                            <Field label="SEO title" error={errors['meta.seo_title']}>
                                <input
                                    value={form.data.meta.seo_title}
                                    onChange={(event) => setMeta('seo_title', event.target.value)}
                                    className="input"
                                />
                            </Field>
                            <Field label="Canonical URL" error={errors['meta.canonical_url']}>
                                <input
                                    value={form.data.meta.canonical_url}
                                    onChange={(event) => setMeta('canonical_url', event.target.value)}
                                    className="input"
                                />
                            </Field>
                            <Field
                                label="Meta description"
                                error={errors['meta.seo_description']}
                                className="md:col-span-2"
                            >
                                <textarea
                                    value={form.data.meta.seo_description}
                                    onChange={(event) => setMeta('seo_description', event.target.value)}
                                    rows={2}
                                    className="input"
                                />
                            </Field>
                            <Field label="Open Graph image URL" error={errors['meta.og_image']}>
                                <input
                                    value={form.data.meta.og_image}
                                    onChange={(event) => setMeta('og_image', event.target.value)}
                                    className="input"
                                />
                            </Field>
                            <label className="flex items-center gap-2 self-end pb-2 text-sm">
                                <input
                                    type="checkbox"
                                    checked={form.data.meta.noindex}
                                    onChange={(event) => setMeta('noindex', event.target.checked)}
                                />
                                Hide from search engines (noindex)
                            </label>
                        </div>
                    </div>
                </div>

                <aside className="flex flex-col gap-5">
                    <div className="card flex flex-col gap-4 p-5">
                        <Field label="Status" error={errors.status}>
                            <select
                                value={form.data.status}
                                onChange={(event) => form.setData('status', event.target.value as PostStatus)}
                                className="input"
                            >
                                <option value="draft">Draft</option>
                                <option value="published">Published</option>
                            </select>
                        </Field>
                        <Field label="Publish date" error={errors.published_at} hint="Defaults to now when publishing.">
                            <input
                                type="datetime-local"
                                value={form.data.published_at}
                                onChange={(event) => form.setData('published_at', event.target.value)}
                                className="input"
                            />
                        </Field>
                        <Field label="Featured media ID" error={errors.featured_media_id}>
                            <input
                                type="number"
                                min={1}
                                value={form.data.featured_media_id}
                                onChange={(event) => form.setData('featured_media_id', event.target.value)}
                                className="input"
                            />
                        </Field>
                        <div className="flex items-center justify-between gap-2">
                            {post ? (
                                <button type="button" onClick={destroy} className="btn-danger">
                                    Delete
                                </button>
                            ) : (
                                <span />
                            )}
                            <button type="submit" disabled={form.processing} className="btn-primary">
                                {form.processing ? 'Saving…' : 'Save'}
                            </button>
                        </div>
                    </div>

                    {kind === 'page' && (
                        <div className="card flex flex-col gap-4 p-5">
                            <h2 className="font-semibold">Page attributes</h2>
                            <Field label="Parent" error={errors.parent_id}>
                                <select
                                    value={form.data.parent_id}
                                    onChange={(event) => form.setData('parent_id', event.target.value)}
                                    className="input"
                                >
                                    <option value="">(none)</option>
                                    {parents.map((parent) => (
                                        <option key={parent.id} value={parent.id}>
                                            {parent.title}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                            <Field label="Order" error={errors.menu_order}>
                                <input
                                    type="number"
                                    value={form.data.menu_order}
                                    onChange={(event) => form.setData('menu_order', Number(event.target.value))}
                                    className="input"
                                />
                            </Field>
                            <Field
                                label="Template"
                                error={errors.template}
                                hint="Theme template name, e.g. full-width."
                            >
                                <input
                                    value={form.data.template}
                                    onChange={(event) => form.setData('template', event.target.value)}
                                    className="input"
                                />
                            </Field>
                        </div>
                    )}

                    <div className="card flex flex-col gap-4 p-5">
                        <TermChecklist
                            title="Categories"
                            terms={categories}
                            selected={form.data.term_ids}
                            onToggle={toggleTerm}
                        />
                        <TermChecklist title="Tags" terms={tags} selected={form.data.term_ids} onToggle={toggleTerm} />
                        <Field label="New tags" error={errors.new_tags} hint="Comma separated; created on save.">
                            <input
                                value={form.data.new_tags}
                                onChange={(event) => form.setData('new_tags', event.target.value)}
                                className="input"
                            />
                        </Field>
                    </div>
                </aside>
            </form>
        </AdminLayout>
    );
}

function TermChecklist({
    title,
    terms,
    selected,
    onToggle,
}: {
    title: string;
    terms: Term[];
    selected: number[];
    onToggle: (id: number) => void;
}) {
    return (
        <fieldset className="flex flex-col gap-2">
            <legend className="mb-1 text-sm font-medium text-zinc-700 dark:text-zinc-300">{title}</legend>
            {terms.length === 0 && <span className="text-xs text-zinc-500">None yet.</span>}
            <div className="flex max-h-48 flex-col gap-1 overflow-y-auto">
                {terms.map((term) => (
                    <label key={term.id} className="flex items-center gap-2 text-sm">
                        <input
                            type="checkbox"
                            checked={selected.includes(term.id)}
                            onChange={() => onToggle(term.id)}
                        />
                        {term.name}
                    </label>
                ))}
            </div>
        </fieldset>
    );
}
