import { Link } from '@inertiajs/react';
import BuildButtons from '@/components/BuildButtons';
import { StatusBadge } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate } from '@/lib';
import type { Build, PostSummary } from '@/types';

interface Counts {
    published: number;
    draft: number;
}

interface Props {
    counts: { posts: Counts; pages: Counts };
    recent: PostSummary[];
    last_build: Build | null;
}

export default function Dashboard({ counts, recent, last_build }: Props) {
    return (
        <AdminLayout title="Dashboard" actions={<BuildButtons />}>
            <section className="card flex flex-col gap-2 border-indigo-200 bg-indigo-50/60 p-5 dark:border-indigo-900 dark:bg-indigo-950/40">
                <h2 className="font-semibold">Write with Claude</h2>
                <p className="text-sm text-zinc-600 dark:text-zinc-300">
                    This CMS is designed to be driven by Claude through its MCP server: ask Claude to draft posts,
                    organise pages and menus, and publish the site. Create an API token and add the server to Claude
                    Code with one command. This admin is for reviewing and polishing what Claude writes.
                </p>
                <div>
                    <Link
                        href="/admin/api-tokens"
                        className="text-sm font-medium text-indigo-700 hover:underline dark:text-indigo-300"
                    >
                        Connect Claude →
                    </Link>
                </div>
            </section>

            <section className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Stat label="Published posts" value={counts.posts.published} href="/admin/posts?status=published" />
                <Stat label="Draft posts" value={counts.posts.draft} href="/admin/posts?status=draft" />
                <Stat label="Published pages" value={counts.pages.published} href="/admin/pages?status=published" />
                <Stat label="Draft pages" value={counts.pages.draft} href="/admin/pages?status=draft" />
            </section>

            <div className="grid gap-6 lg:grid-cols-3">
                <section className="card lg:col-span-2">
                    <div className="flex items-center justify-between border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
                        <h2 className="font-semibold">Recently updated posts</h2>
                        <Link
                            href="/admin/posts/create"
                            className="text-sm text-indigo-600 hover:underline dark:text-indigo-400"
                        >
                            New post
                        </Link>
                    </div>
                    <ul className="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {recent.map((post) => (
                            <li key={post.id} className="flex items-center justify-between gap-4 px-5 py-3">
                                <Link
                                    href={`/admin/posts/${post.id}/edit`}
                                    className="truncate font-medium hover:underline"
                                >
                                    {post.title}
                                </Link>
                                <div className="flex shrink-0 items-center gap-3 text-xs text-zinc-500">
                                    {formatDate(post.updated_at)}
                                    <StatusBadge status={post.status} />
                                </div>
                            </li>
                        ))}
                        {recent.length === 0 && <li className="px-5 py-6 text-sm text-zinc-500">No posts yet.</li>}
                    </ul>
                </section>

                <section className="card flex flex-col gap-3 p-5">
                    <h2 className="font-semibold">Last build</h2>
                    {last_build ? (
                        <div className="flex flex-col gap-2 text-sm">
                            <div className="flex items-center gap-2">
                                <span>#{last_build.id}</span>
                                <StatusBadge status={last_build.status} />
                                {last_build.deploy && <span className="text-xs text-zinc-500">deployed</span>}
                            </div>
                            <div className="text-zinc-500">
                                {last_build.pages_rendered} pages · {last_build.files_uploaded} files uploaded
                            </div>
                            <div className="text-zinc-500">Finished {formatDate(last_build.finished_at)}</div>
                        </div>
                    ) : (
                        <p className="text-sm text-zinc-500">The site has never been built.</p>
                    )}
                    <div className="flex gap-3 text-sm">
                        <Link href="/admin/builds" className="text-indigo-600 hover:underline dark:text-indigo-400">
                            All builds
                        </Link>
                        <a
                            href="/_site/"
                            target="_blank"
                            rel="noreferrer"
                            className="text-indigo-600 hover:underline dark:text-indigo-400"
                        >
                            Preview site ↗
                        </a>
                    </div>
                </section>
            </div>
        </AdminLayout>
    );
}

function Stat({ label, value, href }: { label: string; value: number; href: string }) {
    return (
        <Link href={href} className="card flex flex-col gap-1 p-5 hover:border-indigo-300 dark:hover:border-indigo-700">
            <span className="text-sm text-zinc-500">{label}</span>
            <span className="text-3xl font-semibold tabular-nums">{value}</span>
        </Link>
    );
}
