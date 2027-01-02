import { useEffect } from 'react';

const DEFAULT_ICON = '/favicon.svg';

export function downFavicon(count: number): string {
    const label = count > 99 ? '99+' : String(count);
    const size = [38, 30, 22][label.length - 1];
    const title = count === 1 ? '1 monitor down' : `${label} monitors down`;
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" fill="none" role="img" aria-label="${title}"><title>${title}</title><rect width="64" height="64" rx="16" fill="#E11D1D"/><text x="32" y="32" dy=".38em" text-anchor="middle" fill="#FDFFF8" font-family="Inter, ui-sans-serif, system-ui, sans-serif" font-size="${size}" font-weight="700">${label}</text></svg>`;
    return `data:image/svg+xml;base64,${btoa(svg)}`;
}

/** Shows how many monitors are down in the tab icon while the page is open. */
export function useDownFavicon(count: number) {
    useEffect(() => {
        const link = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
        if (!link || count < 1) {
            return;
        }
        link.href = downFavicon(count);
        return () => {
            link.href = DEFAULT_ICON;
        };
    }, [count]);
}
