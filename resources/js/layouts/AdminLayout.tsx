import { Head, Link, usePage } from '@inertiajs/react';
import { useEffect, useState, type ReactNode } from 'react';
import { cx } from '@/lib';
import type { SharedProps } from '@/types';

const navigation = [
    { label: 'Dashboard', href: '/admin', match: /^\/admin\/?$/ },
    { label: 'Posts', href: '/admin/posts', match: /^\/admin\/posts/ },
    { label: 'Pages', href: '/admin/pages', match: /^\/admin\/pages/ },
    { label: 'Categories & Tags', href: '/admin/terms', match: /^\/admin\/terms/ },
    { label: 'Menus', href: '/admin/menus', match: /^\/admin\/menus/ },
    { label: 'Media', href: '/admin/media', match: /^\/admin\/media/ },
    { label: 'Settings', href: '/admin/settings/edit', match: /^\/admin\/settings/ },
    { label: 'Builds', href: '/admin/builds', match: /^\/admin\/builds/ },
    { label: 'API tokens', href: '/admin/api-tokens', match: /^\/admin\/api-tokens/ },
];

interface Props {
    title: string;
    actions?: ReactNode;
    children: ReactNode;
}

export default function AdminLayout({ title, actions, children }: Props) {
    const page = usePage<SharedProps>();
    const { auth, name, status } = page.props;
    const path = page.url.split('?')[0];

    return (
        <div className="flex min-h-screen">
            <Head title={`${title} · ${name}`} />
            <aside className="hidden w-60 shrink-0 flex-col border-r border-zinc-200 bg-white md:flex dark:border-zinc-800 dark:bg-zinc-900">
                <div className="px-5 py-5 text-base font-semibold tracking-tight">{name}</div>
                <nav className="flex flex-1 flex-col gap-0.5 px-3">
                    {navigation.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            prefetch
                            className={cx(
                                'rounded-md px-3 py-2 text-sm font-medium',
                                item.match.test(path)
                                    ? 'bg-indigo-50 text-indigo-700 dark:bg-indigo-500/10 dark:text-indigo-300'
                                    : 'text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100',
                            )}
                        >
                            {item.label}
                        </Link>
                    ))}
                </nav>
                <div className="flex flex-col gap-2 border-t border-zinc-200 p-4 text-sm dark:border-zinc-800">
                    <div className="truncate text-zinc-500">{auth.user?.email}</div>
                    <div className="flex items-center justify-between">
                        <Link
                            href="/admin/logout"
                            method="post"
                            as="button"
                            className="text-zinc-600 hover:underline dark:text-zinc-300"
                        >
                            Log out
                        </Link>
                        <ThemeToggle />
                    </div>
                </div>
            </aside>

            <div className="flex min-w-0 flex-1 flex-col">
                <nav className="flex gap-3 overflow-x-auto border-b border-zinc-200 bg-white px-4 py-3 text-sm md:hidden dark:border-zinc-800 dark:bg-zinc-900">
                    {navigation.map((item) => (
                        <Link key={item.href} href={item.href} className="whitespace-nowrap">
                            {item.label}
                        </Link>
                    ))}
                </nav>
                <header className="flex flex-wrap items-center justify-between gap-4 px-6 pt-8 pb-4 lg:px-10">
                    <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
                    {actions && <div className="flex items-center gap-2">{actions}</div>}
                </header>
                <main className="flex flex-col gap-6 px-6 pb-12 lg:px-10">
                    {typeof status === 'string' && <Notice tone="info">{status}</Notice>}
                    <FlashMessages />
                    {children}
                </main>
            </div>
        </div>
    );
}

function FlashMessages() {
    const { toast, error } = usePage().flash;
    const [visible, setVisible] = useState(true);

    useEffect(() => {
        setVisible(true);
        const timer = setTimeout(() => setVisible(false), 6000);
        return () => clearTimeout(timer);
    }, [toast, error]);

    if (!visible) {
        return null;
    }

    return (
        <>
            {typeof toast === 'string' && <Notice tone="success">{toast}</Notice>}
            {typeof error === 'string' && <Notice tone="error">{error}</Notice>}
        </>
    );
}

export function Notice({ tone, children }: { tone: 'success' | 'error' | 'info'; children: ReactNode }) {
    const tones = {
        success:
            'border-emerald-200 bg-emerald-50 text-emerald-800 dark:border-emerald-900 dark:bg-emerald-950 dark:text-emerald-200',
        error: 'border-red-200 bg-red-50 text-red-800 dark:border-red-900 dark:bg-red-950 dark:text-red-200',
        info: 'border-indigo-200 bg-indigo-50 text-indigo-800 dark:border-indigo-900 dark:bg-indigo-950 dark:text-indigo-200',
    };

    return (
        <div role="status" className={cx('rounded-md border px-4 py-3 text-sm', tones[tone])}>
            {children}
        </div>
    );
}

function ThemeToggle() {
    const [dark, setDark] = useState(false);

    useEffect(() => setDark(document.documentElement.classList.contains('dark')), []);

    function toggle() {
        const next = !dark;
        document.documentElement.classList.toggle('dark', next);
        localStorage.setItem('theme', next ? 'dark' : 'light');
        setDark(next);
    }

    return (
        <button type="button" onClick={toggle} className="text-zinc-500 hover:text-zinc-900 dark:hover:text-zinc-100">
            {dark ? 'Light mode' : 'Dark mode'}
        </button>
    );
}
