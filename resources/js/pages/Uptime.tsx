import { Form, Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

type Health = 'up' | 'degraded' | 'down';

interface Check {
    id: number;
    health: Health;
    cert_days: number | null;
    keyword_found: boolean | null;
    status: number | null;
    response_ms: number;
    created_at: string;
}

interface Stats {
    checks: number;
    uptime_pct: number | null;
    p50_ms: number | null;
    p95_ms: number | null;
    p99_ms: number | null;
}

interface Site {
    id: number;
    url: string;
    expected_status: number | null;
    keyword: string | null;
    stats: Stats;
    checks: Check[];
}

interface Incident {
    id: number;
    url: string;
    cause: string | null;
    started_at: string;
    resolved_at: string | null;
    duration_secs: number | null;
}

interface Props {
    sites: Site[];
    incidents: Incident[];
}

export default function Uptime({ sites, incidents }: Props) {
    const updatedAt = useLiveUpdates();

    const latest = sites.flatMap((site) => site.checks.slice(-1));
    const up = latest.filter((check) => check.health !== 'down');

    return (
        <div className="min-h-screen bg-white px-6 py-10 text-[#1b1b18]">
            <main className="mx-auto flex max-w-5xl flex-col gap-8">
                <header className="flex flex-wrap items-baseline justify-between gap-2">
                    <h1 className="text-2xl font-medium">Uptime wall</h1>
                    <Link href="/performance" className="text-sm underline underline-offset-4">
                        Performance
                    </Link>
                    <p className="text-sm text-[#706f6c]">
                        <span className={updatedAt ? 'text-emerald-700' : ''}>
                            {updatedAt ? `● live · ${updatedAt}` : '○ connecting'}
                        </span>{' '}
                        ·{' '}
                        {latest.length === 0
                            ? 'Waiting for the first checks'
                            : `${up.length} of ${latest.length} sites up`}
                    </p>
                </header>

                <AddSite />

                {incidents.length > 0 && <Incidents incidents={incidents} />}

                {sites.length === 0 && <p className="text-sm text-[#706f6c]">No sites yet. Add one above.</p>}

                {sites.length > 0 && (
                    <ul className="divide-y divide-[#1b1b18]/10 rounded-lg border border-[#1b1b18]/10">
                        {sites.map((site) => (
                            <SiteRow key={site.id} site={site} />
                        ))}
                    </ul>
                )}
            </main>
        </div>
    );
}

function useLiveUpdates() {
    const [updatedAt, setUpdatedAt] = useState<string | null>(null);

    useEffect(() => {
        const source = new EventSource('/uptime/live');

        source.addEventListener('update', (event) => {
            if (event.data === '</stream>') {
                source.close();

                return;
            }

            router.reload({
                only: ['sites', 'incidents'],
                onSuccess: () => setUpdatedAt(new Date().toLocaleTimeString()),
            });
        });
        source.onopen = () => setUpdatedAt(new Date().toLocaleTimeString());
        source.onerror = () => setUpdatedAt(null);

        return () => source.close();
    }, []);

    return updatedAt;
}

function Incidents({ incidents }: { incidents: Incident[] }) {
    return (
        <section className="flex flex-col gap-2">
            <h2 className="text-sm font-medium">Incidents</h2>
            <ul className="divide-y divide-[#1b1b18]/10 rounded-lg border border-[#1b1b18]/10">
                {incidents.map((incident) => (
                    <li
                        key={incident.id}
                        className="flex flex-wrap items-baseline justify-between gap-2 px-5 py-3 text-sm"
                    >
                        <span className="font-medium wrap-break-word">{new URL(incident.url).host}</span>
                        <span className="text-xs text-[#706f6c]">
                            {incident.cause ?? 'Unknown cause'} · started{' '}
                            {incident.started_at.slice(0, 16).replace('T', ' ')} UTC
                        </span>
                        {incident.duration_secs === null ? (
                            <span className="text-red-700">▲ Ongoing</span>
                        ) : (
                            <span className="text-emerald-700">
                                ✓ Resolved after {duration(incident.duration_secs)}
                            </span>
                        )}
                    </li>
                ))}
            </ul>
        </section>
    );
}

function duration(seconds: number) {
    return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
}

function AddSite() {
    return (
        <Form action="/sites" method="post" resetOnSuccess options={{ preserveScroll: true }}>
            {({ errors, processing }) => (
                <div className="flex flex-col gap-2">
                    <label htmlFor="url" className="text-sm font-medium">
                        Add a site
                    </label>
                    <div className="flex flex-col gap-3 sm:flex-row">
                        <input
                            id="url"
                            name="url"
                            type="url"
                            required
                            maxLength={255}
                            placeholder="https://example.com"
                            aria-invalid={errors.url ? true : undefined}
                            aria-describedby={errors.url ? 'url-error' : undefined}
                            className="min-w-0 rounded border border-[#706f6c] px-3 py-2 text-sm sm:flex-1"
                        />
                        <button
                            type="submit"
                            disabled={processing}
                            className="cursor-pointer rounded bg-[#1b1b18] px-4 py-2 text-sm text-white disabled:cursor-default disabled:opacity-60"
                        >
                            {processing ? 'Adding…' : 'Add site'}
                        </button>
                    </div>
                    <div className="flex flex-col gap-3 sm:flex-row">
                        <input
                            name="expected_status"
                            type="number"
                            min={100}
                            max={599}
                            aria-label="Expected status (optional)"
                            placeholder="Expected status, e.g. 200"
                            aria-invalid={errors.expected_status ? true : undefined}
                            className="min-w-0 rounded border border-[#706f6c] px-3 py-2 text-sm sm:flex-1"
                        />
                        <input
                            name="keyword"
                            type="text"
                            maxLength={100}
                            aria-label="Keyword to find in the page (optional)"
                            placeholder="Keyword the page must contain"
                            aria-invalid={errors.keyword ? true : undefined}
                            className="min-w-0 rounded border border-[#706f6c] px-3 py-2 text-sm sm:flex-1"
                        />
                    </div>
                    {errors.url && (
                        <p id="url-error" role="alert" className="text-sm text-red-700">
                            {errors.url}
                        </p>
                    )}
                    {errors.expected_status && (
                        <p id="expected_status-error" role="alert" className="text-sm text-red-700">
                            {errors.expected_status}
                        </p>
                    )}
                    {errors.keyword && (
                        <p id="keyword-error" role="alert" className="text-sm text-red-700">
                            {errors.keyword}
                        </p>
                    )}
                </div>
            )}
        </Form>
    );
}

function SiteRow({ site }: { site: Site }) {
    const latest = site.checks.at(-1);
    const slowest = Math.max(1, ...site.checks.map((check) => check.response_ms));

    return (
        <li className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-3 px-5 py-4 sm:grid-cols-[minmax(0,1fr)_4rem_7rem_5rem_6rem] md:gap-x-6 md:grid-cols-[minmax(0,1fr)_4rem_10rem_5rem_6rem]">
            <div className="flex min-w-0 flex-col gap-1">
                <h2 className="font-medium wrap-break-word">{new URL(site.url).host}</h2>
                <p className="text-xs text-[#706f6c]">
                    {latest
                        ? `${describe(latest)} · checked at ${latest.created_at.slice(11, 19)} UTC`
                        : 'Not checked yet'}
                    {latest?.cert_days != null && ` · cert: ${latest.cert_days} days`}
                </p>
                {site.stats.uptime_pct !== null && (
                    <p className="text-xs text-[#706f6c] tabular-nums">
                        {`24h: ${site.stats.uptime_pct.toFixed(2)}% up · p50/p95/p99 ${site.stats.p50_ms ?? '–'}/${site.stats.p95_ms ?? '–'}/${site.stats.p99_ms ?? '–'} ms · ${site.stats.checks} checks`}
                    </p>
                )}
            </div>

            <Status check={latest} />

            <div aria-hidden className="col-span-2 flex h-8 items-end gap-1 sm:col-span-1 sm:gap-0.5 md:gap-1">
                {site.checks.map((check) => (
                    <div
                        key={check.id}
                        title={`${describe(check)}, ${check.response_ms} ms`}
                        className={`min-h-1 max-w-2 flex-1 rounded-sm ${BAR[check.health]}`}
                        style={{ height: `${(check.response_ms / slowest) * 100}%` }}
                    />
                ))}
            </div>

            <p className="tabular-nums sm:text-right">
                {latest && latest.status !== null ? `${latest.response_ms} ms` : '–'}
            </p>

            <Form
                className="justify-self-end"
                action={`/sites/${site.id}`}
                method="delete"
                options={{ preserveScroll: true }}
                onBefore={() => confirm(`Delete ${site.url} and its check history?`)}
            >
                {({ processing }) => (
                    <button
                        type="submit"
                        disabled={processing}
                        aria-label={`Delete ${site.url}`}
                        className="cursor-pointer rounded border border-[#1b1b18]/20 px-3 py-1.5 text-sm text-red-700 hover:border-red-700 disabled:cursor-default disabled:opacity-60"
                    >
                        {processing ? 'Deleting…' : 'Delete'}
                    </button>
                )}
            </Form>
        </li>
    );
}

function Status({ check }: { check?: Check }) {
    if (!check) {
        return <span className="justify-self-end text-sm sm:justify-self-start text-[#706f6c]">Waiting</span>;
    }

    const { label, text } = BADGE[check.health];

    return <span className={`justify-self-end text-sm sm:justify-self-start ${text}`}>{label}</span>;
}

const BAR: Record<Health, string> = {
    up: 'bg-emerald-500',
    degraded: 'bg-amber-500',
    down: 'bg-red-500',
};

const BADGE: Record<Health, { label: string; text: string }> = {
    up: { label: '● Up', text: 'text-emerald-700' },
    degraded: { label: '◐ Slow', text: 'text-amber-700' },
    down: { label: '▲ Down', text: 'text-red-700' },
};

function describe(check: Check) {
    if (check.status === null) {
        return 'No response';
    }

    return `HTTP ${check.status}${check.keyword_found === false ? ' · keyword missing' : ''}`;
}
