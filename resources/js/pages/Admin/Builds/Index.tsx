import BuildButtons from '@/components/BuildButtons';
import { EmptyState, StatusBadge } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate } from '@/lib';
import type { Build } from '@/types';

export default function Index({ builds }: { builds: Build[] }) {
    return (
        <AdminLayout
            title="Builds"
            actions={
                <>
                    <a href="/_site/" target="_blank" rel="noreferrer" className="btn-secondary">
                        Preview site ↗
                    </a>
                    <BuildButtons />
                </>
            }
        >
            <div className="card overflow-hidden">
                <ul className="divide-y divide-zinc-200 dark:divide-zinc-800">
                    {builds.map((build) => (
                        <li key={build.id} className="px-5 py-3 text-sm">
                            <details>
                                <summary className="flex cursor-pointer flex-wrap items-center gap-3">
                                    <span className="font-medium">#{build.id}</span>
                                    <StatusBadge status={build.status} />
                                    <span className="text-zinc-500">
                                        {build.deploy ? 'Build & deploy' : 'Build only'}
                                    </span>
                                    <span className="text-zinc-500">
                                        {build.pages_rendered} pages · {build.files_uploaded} uploaded
                                    </span>
                                    <span className="ml-auto text-zinc-500">{formatDate(build.created_at)}</span>
                                </summary>
                                <pre className="mt-3 max-h-96 overflow-auto rounded-md bg-zinc-950 p-4 font-mono text-xs whitespace-pre-wrap text-zinc-100">
                                    {build.log || 'No log output.'}
                                </pre>
                            </details>
                        </li>
                    ))}
                </ul>
                {builds.length === 0 && <EmptyState>No builds yet. Build the site to generate static HTML.</EmptyState>}
            </div>
        </AdminLayout>
    );
}
