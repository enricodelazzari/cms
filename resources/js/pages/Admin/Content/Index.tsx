import { Link, router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';
import { EmptyState, Pagination, StatusBadge } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { cx, formatDate } from '@/lib';
import type { Paginator, PostKind, PostStatus, PostSummary } from '@/types';

interface Props {
    kind: PostKind;
    posts: Paginator<PostSummary>;
    filters: { status: PostStatus | null; search: string };
}

export default function Index({ kind, posts, filters }: Props) {
    const base = kind === 'post' ? '/admin/posts' : '/admin/pages';
    const [search, setSearch] = useState(filters.search);

    function visit(params: { status?: PostStatus | null; search?: string }) {
        const query = { status: filters.status, search: filters.search, ...params };
        router.get(base, Object.fromEntries(Object.entries(query).filter(([, value]) => value)), {
            preserveState: true,
            replace: true,
        });
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        visit({ search });
    }

    const tabs: { label: string; status: PostStatus | null }[] = [
        { label: 'All', status: null },
        { label: 'Published', status: 'published' },
        { label: 'Drafts', status: 'draft' },
    ];

    return (
        <AdminLayout
            title={kind === 'post' ? 'Posts' : 'Pages'}
            actions={
                <Link href={`${base}/create`} className="btn-primary">
                    New {kind}
                </Link>
            }
        >
            <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex gap-1 rounded-lg bg-zinc-100 p-1 text-sm dark:bg-zinc-900">
                    {tabs.map((tab) => (
                        <button
                            key={tab.label}
                            type="button"
                            onClick={() => visit({ status: tab.status })}
                            className={cx(
                                'rounded-md px-3 py-1.5 font-medium',
                                filters.status === tab.status
                                    ? 'bg-white shadow-xs dark:bg-zinc-800'
                                    : 'text-zinc-500 hover:text-zinc-900 dark:hover:text-zinc-100',
                            )}
                        >
                            {tab.label}
                        </button>
                    ))}
                </div>
                <form onSubmit={submit} className="flex gap-2">
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                        placeholder={`Search ${kind}s…`}
                        className="input w-64"
                    />
                    <button type="submit" className="btn-secondary">
                        Search
                    </button>
                </form>
            </div>

            <div className="card overflow-hidden">
                <table className="w-full text-left text-sm">
                    <thead className="border-b border-zinc-200 bg-zinc-50 text-xs tracking-wide text-zinc-500 uppercase dark:border-zinc-800 dark:bg-zinc-900/60">
                        <tr>
                            <th className="px-5 py-3 font-medium">Title</th>
                            <th className="px-5 py-3 font-medium">Status</th>
                            <th className="px-5 py-3 font-medium">Published</th>
                            <th className="px-5 py-3 font-medium">Updated</th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {posts.data.map((post) => (
                            <tr key={post.id} className="hover:bg-zinc-50 dark:hover:bg-zinc-800/40">
                                <td className="px-5 py-3">
                                    <Link href={`${base}/${post.id}/edit`} className="font-medium hover:underline">
                                        {post.title}
                                    </Link>
                                    <div className="text-xs text-zinc-500">/{post.slug}</div>
                                </td>
                                <td className="px-5 py-3">
                                    <StatusBadge status={post.status} />
                                </td>
                                <td className="px-5 py-3 text-zinc-500">{formatDate(post.published_at)}</td>
                                <td className="px-5 py-3 text-zinc-500">{formatDate(post.updated_at)}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
                {posts.data.length === 0 && <EmptyState>Nothing here yet. Ask Claude to write something!</EmptyState>}
            </div>
            <Pagination paginator={posts} />
        </AdminLayout>
    );
}
