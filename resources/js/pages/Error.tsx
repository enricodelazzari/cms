import { Link } from '@inertiajs/react';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen flex-col items-center justify-center gap-6 px-6">
            <main className="flex items-center gap-4 text-zinc-500">
                <span className="border-r border-zinc-300 pr-4 text-lg font-medium text-zinc-900 dark:border-zinc-700 dark:text-zinc-100">
                    {error.status}
                </span>
                <p className="text-sm">{error.message}</p>
            </main>
            <Link href="/admin" className="text-sm text-indigo-600 hover:underline dark:text-indigo-400">
                Back to the admin
            </Link>
        </div>
    );
}
