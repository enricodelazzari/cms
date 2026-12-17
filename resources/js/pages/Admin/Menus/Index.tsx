import { Link } from '@inertiajs/react';
import { EmptyState } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { Menu, MenuItem } from '@/types';

function countItems(items: MenuItem[]): number {
    return items.reduce((total, item) => total + 1 + countItems(item.children ?? []), 0);
}

export default function Index({ menus }: { menus: Menu[] }) {
    return (
        <AdminLayout
            title="Menus"
            actions={
                <Link href="/admin/menus/create" className="btn-primary">
                    New menu
                </Link>
            }
        >
            <div className="card overflow-hidden">
                <ul className="divide-y divide-zinc-200 dark:divide-zinc-800">
                    {menus.map((menu) => (
                        <li key={menu.id} className="flex items-center justify-between px-5 py-3 text-sm">
                            <Link href={`/admin/menus/${menu.id}/edit`} className="font-medium hover:underline">
                                {menu.name}
                            </Link>
                            <span className="text-zinc-500">
                                <code>{menu.location}</code> · {countItems(menu.items)} items
                            </span>
                        </li>
                    ))}
                </ul>
                {menus.length === 0 && <EmptyState>No menus yet.</EmptyState>}
            </div>
        </AdminLayout>
    );
}
