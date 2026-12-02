type Check = {
    success: boolean;
    latency_ms: number | null;
};

export default function Heartbeat({ checks }: { checks: Check[] }) {
    const bars = checks.slice(-40);
    while (bars.length < 40) {
        bars.unshift({ success: true, latency_ms: null });
    }

    return (
        <div className="flex h-8 items-end gap-px" aria-hidden>
            {bars.map((check, index) => {
                const height =
                    check.latency_ms == null
                        ? 40
                        : Math.max(18, Math.min(100, Math.round((check.latency_ms / 2000) * 100)));
                return (
                    <span
                        key={`${index}-${check.latency_ms ?? 'x'}`}
                        className={`w-[3px] rounded-sm ${check.success ? 'bg-nm-celadon/80' : 'bg-nm-down'}`}
                        style={{ height: `${height}%` }}
                    />
                );
            })}
        </div>
    );
}
