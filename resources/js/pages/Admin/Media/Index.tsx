import { Form, Link, router } from '@inertiajs/react';
import { EmptyState, Field } from '@/components/ui';
import AdminLayout, { Notice } from '@/layouts/AdminLayout';

interface MediaItem {
    id: number;
    file_name: string;
    mime_type: string;
    size: number;
    alt: string | null;
    url: string;
    conversions: Record<string, string>;
}

interface Props {
    items: MediaItem[];
    error: string | null;
    page: number;
    has_more: boolean;
}

function formatSize(bytes: number): string {
    return bytes < 1024 * 1024 ? `${Math.round(bytes / 1024)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export default function Index({ items, error, page, has_more }: Props) {
    return (
        <AdminLayout title="Media">
            {error && <Notice tone="error">The media library is unavailable: {error}</Notice>}

            <Form
                action="/admin/media"
                method="post"
                resetOnSuccess
                className="card flex flex-wrap items-end gap-4 p-5"
            >
                {({ errors, processing, progress }) => (
                    <>
                        <Field label="File" error={errors.file} className="min-w-64 flex-1">
                            <input type="file" name="file" required className="input" />
                        </Field>
                        <Field label="Alt text" error={errors.alt} className="min-w-64 flex-1">
                            <input name="alt" className="input" />
                        </Field>
                        <button type="submit" disabled={processing} className="btn-primary">
                            {progress ? `Uploading ${progress.percentage}%` : 'Upload'}
                        </button>
                    </>
                )}
            </Form>

            {items.length === 0 ? (
                <div className="card">
                    <EmptyState>No media yet.</EmptyState>
                </div>
            ) : (
                <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-6">
                    {items.map((item) => (
                        <MediaCard key={item.id} item={item} />
                    ))}
                </div>
            )}

            <div className="flex gap-2">
                {page > 1 && (
                    <Link href={`/admin/media?page=${page - 1}`} className="btn-secondary">
                        Previous
                    </Link>
                )}
                {has_more && (
                    <Link href={`/admin/media?page=${page + 1}`} className="btn-secondary">
                        Next
                    </Link>
                )}
            </div>
        </AdminLayout>
    );
}

function MediaCard({ item }: { item: MediaItem }) {
    const thumb = item.conversions.thumb ?? item.url;

    function destroy() {
        if (confirm(`Delete ${item.file_name}?`)) {
            router.delete(`/admin/media/${item.id}`, { preserveScroll: true });
        }
    }

    return (
        <div className="card flex flex-col overflow-hidden">
            <div className="flex aspect-square items-center justify-center bg-zinc-100 dark:bg-zinc-800">
                {item.mime_type.startsWith('image/') ? (
                    <img src={thumb} alt={item.alt ?? ''} className="h-full w-full object-cover" loading="lazy" />
                ) : (
                    <span className="text-xs text-zinc-500 uppercase">{item.mime_type}</span>
                )}
            </div>
            <div className="flex flex-col gap-2 p-3 text-xs">
                <div className="truncate font-medium" title={item.file_name}>
                    #{item.id} · {item.file_name}
                </div>
                <div className="text-zinc-500">{formatSize(item.size)}</div>
                <Form
                    action={`/admin/media/${item.id}`}
                    method="put"
                    options={{ preserveScroll: true }}
                    className="flex gap-1"
                >
                    {({ errors, processing }) => (
                        <div className="flex w-full flex-col gap-1">
                            <div className="flex gap-1">
                                <input
                                    name="alt"
                                    defaultValue={item.alt ?? ''}
                                    placeholder="Alt text"
                                    className="input py-1 text-xs"
                                />
                                <button type="submit" disabled={processing} className="btn-secondary px-2 py-1 text-xs">
                                    Save
                                </button>
                            </div>
                            {errors.alt && <span className="text-red-600">{errors.alt}</span>}
                        </div>
                    )}
                </Form>
                <button type="button" onClick={destroy} className="btn-danger self-start px-0 py-0 text-xs">
                    Delete
                </button>
            </div>
        </div>
    );
}
