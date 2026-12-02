import { Link } from '@inertiajs/react';

interface Props {
    latency: { requests: number; mean_us: number; p50_us: number; p99_us: number };
    process: { rss_mb: number; threads: number } | null;
    uptime_secs: number;
    checks: number;
    sites: number;
}

function formatUptime(secs: number) {
    const h = Math.floor(secs / 3600);
    const m = Math.floor((secs % 3600) / 60);
    return `${h}h ${m}m ${secs % 60}s`;
}

export default function Performance({ latency, process, uptime_secs, checks, sites }: Props) {
    const stats: [string, string][] = [
        ['Requests served', latency.requests.toLocaleString()],
        ['p50 latency', `${latency.p50_us} µs`],
        ['p99 latency', `${latency.p99_us} µs`],
        ['Memory (RSS)', process ? `${process.rss_mb.toFixed(1)} MB` : 'n/a'],
        ['Threads', process ? String(process.threads) : 'n/a'],
        ['Uptime', formatUptime(uptime_secs)],
        ['Checks recorded', checks.toLocaleString()],
        ['Sites monitored', sites.toLocaleString()],
    ];

    return (
        <div className="min-h-screen bg-white px-6 py-10 text-[#1b1b18]">
            <main className="mx-auto flex max-w-5xl flex-col gap-8">
                <header className="flex flex-wrap items-baseline justify-between gap-2">
                    <h1 className="text-2xl font-medium">Performance</h1>
                    <Link href="/uptime" className="text-sm underline underline-offset-4">
                        Back to uptime wall
                    </Link>
                </header>
                <dl className="grid grid-cols-2 gap-4 sm:grid-cols-4">
                    {stats.map(([label, value]) => (
                        <div key={label} className="rounded-lg border border-[#e3e3e0] p-4">
                            <dt className="text-sm text-[#706f6c]">{label}</dt>
                            <dd className="mt-1 text-xl font-medium">{value}</dd>
                        </div>
                    ))}
                </dl>
                <p className="text-sm text-[#706f6c]">
                    Latencies come from a lock-free log2 histogram, so they are bucket upper bounds.
                </p>
            </main>
        </div>
    );
}
