export function formatDate(value: string | null | undefined): string {
    if (!value) {
        return '—';
    }
    return new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

/** Converts an RFC 3339 timestamp to the value a `datetime-local` input expects. */
export function toLocalInput(value: string | null | undefined): string {
    if (!value) {
        return '';
    }
    const date = new Date(value);
    const offset = date.getTimezoneOffset() * 60_000;
    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

export function fromLocalInput(value: string): string | null {
    return value ? new Date(value).toISOString() : null;
}

export function cx(...classes: (string | false | null | undefined)[]): string {
    return classes.filter(Boolean).join(' ');
}
