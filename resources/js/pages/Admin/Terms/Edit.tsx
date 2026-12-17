import { Form, Link } from '@inertiajs/react';
import { Field } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { Term } from '@/types';

export default function Edit({ term, parents }: { term: Term; parents: Term[] }) {
    return (
        <AdminLayout
            title={`Edit ${term.taxonomy}`}
            actions={
                <Link href="/admin/terms" className="btn-secondary">
                    Back
                </Link>
            }
        >
            <Form action={`/admin/terms/${term.id}`} method="put" className="card flex max-w-xl flex-col gap-4 p-5">
                {({ errors, processing }) => (
                    <>
                        <Field label="Type" error={errors.taxonomy}>
                            <select name="taxonomy" defaultValue={term.taxonomy} className="input">
                                <option value="category">Category</option>
                                <option value="tag">Tag</option>
                            </select>
                        </Field>
                        <Field label="Name" error={errors.name}>
                            <input name="name" defaultValue={term.name} required className="input" />
                        </Field>
                        <Field label="Slug" error={errors.slug}>
                            <input name="slug" defaultValue={term.slug ?? ''} className="input font-mono" />
                        </Field>
                        <Field label="Parent" error={errors.parent_id}>
                            <select name="parent_id" defaultValue={term.parent_id ?? ''} className="input">
                                <option value="">(none)</option>
                                {parents.map((parent) => (
                                    <option key={parent.id} value={parent.id}>
                                        {parent.name}
                                    </option>
                                ))}
                            </select>
                        </Field>
                        <Field label="Description" error={errors.description}>
                            <textarea
                                name="description"
                                defaultValue={term.description ?? ''}
                                rows={3}
                                className="input"
                            />
                        </Field>
                        <div>
                            <button type="submit" disabled={processing} className="btn-primary">
                                Save
                            </button>
                        </div>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}
