import { Form, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { EmptyState, Field } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate } from '@/lib';

interface ApiToken {
    id: number;
    name: string;
    last_used_at: string | null;
    created_at: string;
}

interface NewToken {
    name: string;
    plain: string;
}

function isNewToken(value: unknown): value is NewToken {
    return typeof value === 'object' && value !== null && 'plain' in value && typeof value.plain === 'string';
}

export default function Index({ tokens, mcp_url }: { tokens: ApiToken[]; mcp_url: string }) {
    const { token } = usePage().flash;

    function revoke(apiToken: ApiToken) {
        if (confirm(`Revoke “${apiToken.name}”? Clients using it will lose access immediately.`)) {
            router.delete(`/admin/api-tokens/${apiToken.id}`, { preserveScroll: true });
        }
    }

    return (
        <AdminLayout title="API tokens">
            <section className="card flex flex-col gap-3 p-5 text-sm">
                <h2 className="font-semibold">Connect Claude</h2>
                <p className="text-zinc-600 dark:text-zinc-300">
                    Claude talks to this CMS through the MCP server at <code className="font-mono">{mcp_url}</code>.
                    Create a token below, then register the server in Claude Code. In Claude Desktop or claude.ai, add a
                    custom connector with the same URL and an <code>Authorization: Bearer</code> header.
                </p>
            </section>

            {isNewToken(token) && (
                <section className="card flex flex-col gap-3 border-emerald-300 p-5 text-sm dark:border-emerald-800">
                    <h2 className="font-semibold text-emerald-700 dark:text-emerald-300">
                        Token “{token.name}” created
                    </h2>
                    <p className="text-zinc-600 dark:text-zinc-300">
                        Copy it now. For your security it won't be shown again.
                    </p>
                    <Snippet text={token.plain} />
                    <p className="text-zinc-600 dark:text-zinc-300">Add the MCP server to Claude Code:</p>
                    <Snippet
                        text={`claude mcp add --transport http cms ${mcp_url} --header "Authorization: Bearer ${token.plain}"`}
                    />
                </section>
            )}

            <div className="grid gap-6 lg:grid-cols-[20rem_1fr]">
                <Form
                    action="/admin/api-tokens"
                    method="post"
                    resetOnSuccess
                    className="card flex h-fit flex-col gap-4 p-5"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Token name" error={errors.name} hint="e.g. “Claude Code on my laptop”">
                                <input name="name" required className="input" />
                            </Field>
                            <button type="submit" disabled={processing} className="btn-primary">
                                Create token
                            </button>
                        </>
                    )}
                </Form>

                <div className="card overflow-hidden">
                    <ul className="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {tokens.map((apiToken) => (
                            <li key={apiToken.id} className="flex items-center justify-between gap-4 px-5 py-3 text-sm">
                                <div>
                                    <div className="font-medium">{apiToken.name}</div>
                                    <div className="text-xs text-zinc-500">
                                        Created {formatDate(apiToken.created_at)} · Last used{' '}
                                        {formatDate(apiToken.last_used_at)}
                                    </div>
                                </div>
                                <button type="button" onClick={() => revoke(apiToken)} className="btn-danger">
                                    Revoke
                                </button>
                            </li>
                        ))}
                    </ul>
                    {tokens.length === 0 && <EmptyState>No tokens yet.</EmptyState>}
                </div>
            </div>
        </AdminLayout>
    );
}

function Snippet({ text }: { text: string }) {
    const [copied, setCopied] = useState(false);

    function copy() {
        void navigator.clipboard.writeText(text).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 2000);
        });
    }

    return (
        <div className="flex items-start gap-2">
            <code className="flex-1 overflow-x-auto rounded-md bg-zinc-950 px-3 py-2 font-mono text-xs break-all text-zinc-100">
                {text}
            </code>
            <button type="button" onClick={copy} className="btn-secondary shrink-0 py-1.5 text-xs">
                {copied ? 'Copied' : 'Copy'}
            </button>
        </div>
    );
}
