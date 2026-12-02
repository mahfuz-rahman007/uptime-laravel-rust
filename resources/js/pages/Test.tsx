import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

interface Props {
    laravelVersion: string;
    serverTime: string;
    userCount: number;
}

export default function Test({ laravelVersion, serverTime, userCount }: Props) {
    const [clicks, setClicks] = useState(0);

    return (
        <div className="flex min-h-screen items-center justify-center bg-white px-6 text-[#1b1b18]">
            <main className="flex w-full max-w-md flex-col gap-6">
                <h1 className="text-2xl font-medium">Laravel for Rust test page</h1>

                <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
                    <dt className="text-[#706f6c]">Framework</dt>
                    <dd>v{laravelVersion}</dd>
                    <dt className="text-[#706f6c]">Server time</dt>
                    <dd>{serverTime}</dd>
                    <dt className="text-[#706f6c]">Users in database</dt>
                    <dd>{userCount}</dd>
                </dl>

                <div className="flex gap-3 text-sm">
                    <button
                        type="button"
                        onClick={() => router.reload()}
                        className="cursor-pointer rounded bg-[#1b1b18] px-4 py-2 text-white"
                    >
                        Refresh from server
                    </button>
                    <button
                        type="button"
                        onClick={() => setClicks(clicks + 1)}
                        className="cursor-pointer rounded border border-[#1b1b18]/20 px-4 py-2"
                    >
                        Clicked {clicks} times
                    </button>
                </div>

                <Link href="/" className="text-sm underline underline-offset-4">
                    Back to the welcome page
                </Link>
            </main>
        </div>
    );
}
