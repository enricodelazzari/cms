import { Link, router, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';
import { Field } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { Menu, MenuItem } from '@/types';

interface Row {
    label: string;
    url: string;
    depth: number;
}

function flatten(items: MenuItem[], depth = 0): Row[] {
    return items.flatMap((item) => [
        { label: item.label, url: item.url, depth },
        ...flatten(item.children ?? [], depth + 1),
    ]);
}

function nest(rows: Row[]): MenuItem[] {
    const root: MenuItem[] = [];
    const stack: { depth: number; children: MenuItem[] }[] = [{ depth: -1, children: root }];
    for (const row of rows) {
        const item: MenuItem = { label: row.label, url: row.url, children: [] };
        while (stack[stack.length - 1].depth >= row.depth) {
            stack.pop();
        }
        stack[stack.length - 1].children.push(item);
        stack.push({ depth: row.depth, children: item.children! });
    }
    return root;
}

export default function Edit({ menu }: { menu: Menu | null }) {
    const form = useForm({
        location: menu?.location ?? 'primary',
        name: menu?.name ?? '',
        rows: flatten(menu?.items ?? []),
    });
    const errors = form.errors as Record<string, string | undefined>;
    const [json, setJson] = useState<string | null>(null);
    const [jsonError, setJsonError] = useState<string | null>(null);

    form.transform((data) => ({ location: data.location, name: data.name, items: nest(data.rows) }));

    function update(index: number, changes: Partial<Row>) {
        form.setData(
            'rows',
            form.data.rows.map((row, other) => (other === index ? { ...row, ...changes } : row)),
        );
    }

    function indent(index: number, delta: number) {
        const rows = form.data.rows;
        const max = index === 0 ? 0 : rows[index - 1].depth + 1;
        update(index, { depth: Math.max(0, Math.min(max, rows[index].depth + delta)) });
    }

    function move(index: number, delta: number) {
        const rows = [...form.data.rows];
        const target = index + delta;
        if (target < 0 || target >= rows.length) {
            return;
        }
        [rows[index], rows[target]] = [rows[target], rows[index]];
        rows[0] = { ...rows[0], depth: 0 };
        form.setData('rows', rows);
    }

    function toggleJson() {
        if (json === null) {
            setJson(JSON.stringify(nest(form.data.rows), null, 2));
            return;
        }
        try {
            form.setData('rows', flatten(JSON.parse(json) as MenuItem[]));
            setJson(null);
            setJsonError(null);
        } catch (error) {
            setJsonError(String(error));
        }
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        if (menu) {
            form.put(`/admin/menus/${menu.id}`, { preserveScroll: true });
        } else {
            form.post('/admin/menus');
        }
    }

    function destroy() {
        if (menu && confirm('Delete this menu?')) {
            router.delete(`/admin/menus/${menu.id}`);
        }
    }

    return (
        <AdminLayout
            title={menu ? `Edit menu` : 'New menu'}
            actions={
                <Link href="/admin/menus" className="btn-secondary">
                    Back
                </Link>
            }
        >
            <form onSubmit={submit} className="flex max-w-3xl flex-col gap-6">
                <div className="card grid gap-4 p-5 sm:grid-cols-2">
                    <Field label="Name" error={errors.name}>
                        <input
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            required
                            className="input"
                        />
                    </Field>
                    <Field label="Theme location" error={errors.location} hint="e.g. primary, footer">
                        <input
                            value={form.data.location}
                            onChange={(event) => form.setData('location', event.target.value)}
                            required
                            className="input font-mono"
                        />
                    </Field>
                </div>

                <div className="card flex flex-col gap-3 p-5">
                    <div className="flex items-center justify-between">
                        <h2 className="font-semibold">Items</h2>
                        <button
                            type="button"
                            onClick={toggleJson}
                            className="text-sm text-indigo-600 hover:underline dark:text-indigo-400"
                        >
                            {json === null ? 'Edit as JSON' : 'Apply JSON'}
                        </button>
                    </div>
                    {json !== null ? (
                        <>
                            <textarea
                                value={json}
                                onChange={(event) => setJson(event.target.value)}
                                rows={16}
                                className="input font-mono text-xs"
                            />
                            {jsonError && <p className="text-xs text-red-600">{jsonError}</p>}
                        </>
                    ) : (
                        <>
                            {form.data.rows.map((row, index) => (
                                <div
                                    key={index}
                                    className="flex flex-col gap-1"
                                    style={{ paddingLeft: `${row.depth * 1.75}rem` }}
                                >
                                    <div className="flex items-center gap-2">
                                        <input
                                            value={row.label}
                                            onChange={(event) => update(index, { label: event.target.value })}
                                            placeholder="Label"
                                            className="input"
                                        />
                                        <input
                                            value={row.url}
                                            onChange={(event) => update(index, { url: event.target.value })}
                                            placeholder="/about/"
                                            className="input font-mono"
                                        />
                                        <div className="flex shrink-0 text-zinc-500">
                                            <IconButton label="Move up" onClick={() => move(index, -1)}>
                                                ↑
                                            </IconButton>
                                            <IconButton label="Move down" onClick={() => move(index, 1)}>
                                                ↓
                                            </IconButton>
                                            <IconButton label="Outdent" onClick={() => indent(index, -1)}>
                                                ←
                                            </IconButton>
                                            <IconButton label="Indent" onClick={() => indent(index, 1)}>
                                                →
                                            </IconButton>
                                            <IconButton
                                                label="Remove"
                                                onClick={() =>
                                                    form.setData(
                                                        'rows',
                                                        form.data.rows.filter((_, other) => other !== index),
                                                    )
                                                }
                                            >
                                                ×
                                            </IconButton>
                                        </div>
                                    </div>
                                </div>
                            ))}
                            {Object.entries(errors)
                                .filter(([key]) => key.startsWith('items'))
                                .map(([key, message]) => (
                                    <p key={key} className="text-xs text-red-600">
                                        {key}: {message}
                                    </p>
                                ))}
                            <div>
                                <button
                                    type="button"
                                    onClick={() =>
                                        form.setData('rows', [...form.data.rows, { label: '', url: '', depth: 0 }])
                                    }
                                    className="btn-secondary"
                                >
                                    Add item
                                </button>
                            </div>
                        </>
                    )}
                </div>

                <div className="flex items-center justify-between">
                    {menu ? (
                        <button type="button" onClick={destroy} className="btn-danger">
                            Delete menu
                        </button>
                    ) : (
                        <span />
                    )}
                    <button type="submit" disabled={form.processing || json !== null} className="btn-primary">
                        Save menu
                    </button>
                </div>
            </form>
        </AdminLayout>
    );
}

function IconButton({ label, onClick, children }: { label: string; onClick: () => void; children: string }) {
    return (
        <button
            type="button"
            title={label}
            aria-label={label}
            onClick={onClick}
            className="rounded px-2 py-1 hover:bg-zinc-100 hover:text-zinc-900 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
        >
            {children}
        </button>
    );
}
