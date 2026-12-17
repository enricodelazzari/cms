import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { cx } from '@/lib';
import type { BuildStatus, Paginator, PostStatus } from '@/types';

export function Field({
    label,
    error,
    hint,
    children,
    className,
}: {
    label: string;
    error?: string;
    hint?: ReactNode;
    children: ReactNode;
    className?: string;
}) {
    return (
        <label className={cx('flex flex-col gap-1.5', className)}>
            <span className="text-sm font-medium text-zinc-700 dark:text-zinc-300">{label}</span>
            {children}
            {hint && !error && <span className="text-xs text-zinc-500">{hint}</span>}
            {error && <span className="text-xs text-red-600 dark:text-red-400">{error}</span>}
        </label>
    );
}

const badgeTones: Record<PostStatus | BuildStatus, string> = {
    published: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-500/15 dark:text-emerald-300',
    succeeded: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-500/15 dark:text-emerald-300',
    draft: 'bg-zinc-100 text-zinc-700 dark:bg-zinc-700/40 dark:text-zinc-300',
    pending: 'bg-zinc-100 text-zinc-700 dark:bg-zinc-700/40 dark:text-zinc-300',
    running: 'bg-amber-100 text-amber-800 dark:bg-amber-500/15 dark:text-amber-300',
    failed: 'bg-red-100 text-red-800 dark:bg-red-500/15 dark:text-red-300',
};

export function StatusBadge({ status }: { status: PostStatus | BuildStatus }) {
    return (
        <span className={cx('inline-flex rounded-full px-2 py-0.5 text-xs font-medium capitalize', badgeTones[status])}>
            {status}
        </span>
    );
}

export function Pagination<T>({ paginator }: { paginator: Paginator<T> }) {
    if (paginator.last_page <= 1) {
        return null;
    }

    return (
        <nav className="flex flex-wrap items-center gap-1 text-sm">
            {paginator.links.map((link, index) =>
                link.url ? (
                    <Link
                        key={index}
                        href={link.url}
                        preserveScroll
                        className={cx(
                            'rounded-md px-3 py-1.5',
                            link.active
                                ? 'bg-indigo-600 text-white'
                                : 'text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800',
                        )}
                        dangerouslySetInnerHTML={{ __html: link.label }}
                    />
                ) : (
                    <span
                        key={index}
                        className="px-3 py-1.5 text-zinc-400"
                        dangerouslySetInnerHTML={{ __html: link.label }}
                    />
                ),
            )}
        </nav>
    );
}

export function EmptyState({ children }: { children: ReactNode }) {
    return <div className="px-6 py-12 text-center text-sm text-zinc-500">{children}</div>;
}
