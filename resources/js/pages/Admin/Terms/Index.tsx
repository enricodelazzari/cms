import { Form, Link, router } from '@inertiajs/react';
import { EmptyState, Field } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { Taxonomy, Term } from '@/types';

export default function Index({ terms }: { terms: Term[] }) {
    return (
        <AdminLayout title="Categories & Tags">
            <div className="grid gap-6 lg:grid-cols-[20rem_1fr]">
                <div className="card h-fit p-5">
                    <h2 className="mb-4 font-semibold">Add new</h2>
                    <Form action="/admin/terms" method="post" resetOnSuccess className="flex flex-col gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Type" error={errors.taxonomy}>
                                    <select name="taxonomy" defaultValue="category" className="input">
                                        <option value="category">Category</option>
                                        <option value="tag">Tag</option>
                                    </select>
                                </Field>
                                <Field label="Name" error={errors.name}>
                                    <input name="name" required className="input" />
                                </Field>
                                <Field label="Slug" error={errors.slug} hint="Optional.">
                                    <input name="slug" className="input font-mono" />
                                </Field>
                                <Field label="Description" error={errors.description}>
                                    <textarea name="description" rows={2} className="input" />
                                </Field>
                                <button type="submit" disabled={processing} className="btn-primary">
                                    Add
                                </button>
                            </>
                        )}
                    </Form>
                </div>
                <div className="flex flex-col gap-6">
                    <TermTable title="Categories" taxonomy="category" terms={terms} />
                    <TermTable title="Tags" taxonomy="tag" terms={terms} />
                </div>
            </div>
        </AdminLayout>
    );
}

function TermTable({ title, taxonomy, terms }: { title: string; taxonomy: Taxonomy; terms: Term[] }) {
    const rows = terms.filter((term) => term.taxonomy === taxonomy);

    function destroy(term: Term) {
        if (confirm(`Delete “${term.name}”? Posts keep their content but lose this ${taxonomy}.`)) {
            router.delete(`/admin/terms/${term.id}`, { preserveScroll: true });
        }
    }

    return (
        <section className="card overflow-hidden">
            <h2 className="border-b border-zinc-200 px-5 py-3 font-semibold dark:border-zinc-800">{title}</h2>
            <ul className="divide-y divide-zinc-200 dark:divide-zinc-800">
                {rows.map((term) => (
                    <li key={term.id} className="flex items-center justify-between gap-4 px-5 py-3 text-sm">
                        <div className="min-w-0">
                            <Link href={`/admin/terms/${term.id}/edit`} className="font-medium hover:underline">
                                {term.name}
                            </Link>
                            <span className="ml-2 font-mono text-xs text-zinc-500">{term.slug}</span>
                            {term.description && <p className="truncate text-xs text-zinc-500">{term.description}</p>}
                        </div>
                        <button type="button" onClick={() => destroy(term)} className="btn-danger">
                            Delete
                        </button>
                    </li>
                ))}
            </ul>
            {rows.length === 0 && <EmptyState>No {title.toLowerCase()} yet.</EmptyState>}
        </section>
    );
}
