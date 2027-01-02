import { Head } from '@inertiajs/react';

export default function Error({ error }: { error: { status: number; message: string } }) {
    return (
        <main className="flex min-h-screen flex-col items-center justify-center gap-4 px-6 text-center">
            <Head title={String(error.status)} />
            <img src="/images/logo.svg" alt="" className="size-10" />
            <h1 className="text-4xl font-semibold">{error.status}</h1>
            <p className="nm-muted">{error.message}</p>
            <a href="/" className="nm-btn nm-btn-ghost">
                Go home
            </a>
        </main>
    );
}
