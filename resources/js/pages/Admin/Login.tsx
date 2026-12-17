import { Form, Head, usePage } from '@inertiajs/react';
import { Field } from '@/components/ui';
import type { SharedProps } from '@/types';

export default function Login() {
    const { name, status } = usePage<SharedProps>().props;

    return (
        <div className="flex min-h-screen items-center justify-center px-6">
            <Head title={`Log in · ${name}`} />
            <div className="card w-full max-w-sm p-8">
                <h1 className="mb-1 text-xl font-semibold tracking-tight">{name}</h1>
                <p className="mb-6 text-sm text-zinc-500">Sign in to the admin.</p>
                {typeof status === 'string' && <p className="mb-4 text-sm text-indigo-600">{status}</p>}
                <Form action="/admin/login" method="post" resetOnError={['password']} className="flex flex-col gap-4">
                    {({ errors, processing }) => (
                        <>
                            <Field label="Email" error={errors.email}>
                                <input
                                    type="email"
                                    name="email"
                                    autoComplete="email"
                                    required
                                    autoFocus
                                    className="input"
                                />
                            </Field>
                            <Field label="Password" error={errors.password}>
                                <input
                                    type="password"
                                    name="password"
                                    autoComplete="current-password"
                                    required
                                    className="input"
                                />
                            </Field>
                            <label className="flex items-center gap-2 text-sm text-zinc-600 dark:text-zinc-400">
                                <input type="checkbox" name="remember" value="1" /> Remember me
                            </label>
                            <button type="submit" disabled={processing} className="btn-primary">
                                {processing ? 'Signing in…' : 'Sign in'}
                            </button>
                        </>
                    )}
                </Form>
            </div>
        </div>
    );
}
