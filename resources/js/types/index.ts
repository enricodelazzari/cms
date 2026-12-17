export type PostKind = 'post' | 'page';
export type PostStatus = 'draft' | 'published';
export type Taxonomy = 'category' | 'tag';
export type BuildStatus = 'pending' | 'running' | 'succeeded' | 'failed';

export interface SharedProps {
    name: string;
    app_url: string;
    auth: { user: { id: number; name: string; email: string } | null };
    status?: string | null;
    [key: string]: unknown;
}

export interface PostSummary {
    id: number;
    title: string;
    slug: string | null;
    status: PostStatus;
    published_at: string | null;
    updated_at: string;
}

export interface PostMeta {
    seo_title?: string | null;
    seo_description?: string | null;
    og_image?: string | null;
    canonical_url?: string | null;
    noindex?: boolean;
}

export interface Post extends PostSummary {
    kind: PostKind;
    excerpt: string | null;
    content: string;
    parent_id: number | null;
    menu_order: number;
    template: string | null;
    featured_media_id: number | null;
    meta: PostMeta | null;
}

export interface Term {
    id: number;
    taxonomy: Taxonomy;
    name: string;
    slug: string | null;
    description: string | null;
    parent_id: number | null;
}

export interface MenuItem {
    label: string;
    url: string;
    children?: MenuItem[];
}

export interface Menu {
    id: number;
    location: string;
    name: string;
    items: MenuItem[];
    updated_at: string;
}

export interface Build {
    id: number;
    status: BuildStatus;
    deploy: boolean;
    pages_rendered: number;
    files_uploaded: number;
    log: string | null;
    started_at: string | null;
    finished_at: string | null;
    created_at: string;
}

export interface Paginator<T> {
    data: T[];
    current_page: number;
    last_page: number;
    total: number;
    from: number | null;
    to: number | null;
    links: { url: string | null; label: string; active: boolean }[];
}
