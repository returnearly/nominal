import { Form, Head } from '@inertiajs/react';

export default function Login() {
    return (
        <div className="flex min-h-screen items-center justify-center px-4">
            <Head title="Sign in" />
            <div className="nm-panel w-full max-w-md rounded-2xl p-8">
                <div className="mb-8 text-center">
                    <img src="/images/logo.svg" alt="Nominal" className="mx-auto h-12 w-12" />
                    <h1 className="mt-4 text-2xl font-semibold tracking-tight">Sign in to Nominal</h1>
                    <p className="mt-2 text-sm text-nm-cream/60">Monitor endpoints with Gatus-style conditions.</p>
                </div>
                <Form action="/admin/login" method="post" className="space-y-4">
                    {({ errors, processing }) => (
                        <>
                            <label className="block space-y-1.5 text-sm">
                                <span>Email</span>
                                <input
                                    className="nm-input"
                                    type="email"
                                    name="email"
                                    autoComplete="username"
                                    required
                                />
                                {errors.email && <span className="text-nm-down">{errors.email}</span>}
                            </label>
                            <label className="block space-y-1.5 text-sm">
                                <span>Password</span>
                                <input
                                    className="nm-input"
                                    type="password"
                                    name="password"
                                    autoComplete="current-password"
                                    required
                                />
                                {errors.password && <span className="text-nm-down">{errors.password}</span>}
                            </label>
                            <label className="flex items-center gap-2 text-sm text-nm-cream/70">
                                <input type="checkbox" name="remember" value="1" />
                                Remember me
                            </label>
                            <button type="submit" className="nm-btn nm-btn-primary w-full" disabled={processing}>
                                {processing ? 'Signing in…' : 'Sign in'}
                            </button>
                        </>
                    )}
                </Form>
            </div>
        </div>
    );
}
