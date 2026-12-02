import { config } from '@/config';

/**
 * Party invites (JamInviteLink.kt): `platocord://party/<CODE>` when using the default BitChord
 * server (whose web invite opens BitChord), or `<custom server>/invite/<CODE>` for custom servers.
 */

export const INVITE_ORIGIN = 'platocord://party';
export const BITCHORD_DEFAULT_SERVER_HOST = 'bitchord-listen-together.onrender.com';
export const CODE_LENGTH = 6;

/** Letters and digits only, upper case; null unless it's six of them. */
export function cleanCode(raw: string): string | null {
  const cleaned = raw.replace(/[^A-Za-z0-9]/g, '').toUpperCase();
  return cleaned.length === CODE_LENGTH ? cleaned : null;
}

export function sanitizeServerUrl(raw: string | null | undefined): string | null {
  const trimmed = raw?.trim().replace(/\/+$/, '');
  if (!trimmed) return null;
  const withScheme = /^https?:\/\//i.test(trimmed) ? trimmed : `https://${trimmed}`;
  try {
    return new URL(withScheme).host ? withScheme : null;
  } catch {
    return null;
  }
}

export function isBitChordDefaultServer(raw: string | null | undefined): boolean {
  const url = sanitizeServerUrl(raw);
  if (!url) return false;
  try {
    return new URL(url).hostname.toLowerCase() === BITCHORD_DEFAULT_SERVER_HOST;
  } catch {
    return false;
  }
}

export function parseInvite(value: string): { code: string; serverUrl: string | null } | null {
  let url: URL;
  try {
    url = new URL(value);
  } catch {
    return null;
  }
  const server = sanitizeServerUrl(url.searchParams.get('server'));
  if (url.protocol === 'platocord:' && url.host.toLowerCase() === 'party') {
    const code = cleanCode(url.pathname.replace(/^\/+|\/+$/g, '') || url.searchParams.get('code') || '');
    return code ? { code, serverUrl: server } : null;
  }
  const match = url.pathname.match(/^\/invite\/([A-Za-z0-9]{6})$/);
  if ((url.protocol === 'https:' || url.protocol === 'http:') && match) {
    const defaultOrigin = config.partyServerUrl?.trim().replace(/\/+$/, '').toLowerCase();
    const inferred = defaultOrigin && url.origin.toLowerCase() === defaultOrigin ? null : url.origin;
    return { code: match[1]!.toUpperCase(), serverUrl: server ?? inferred };
  }
  return null;
}

/**
 * The link to share: `platocord://party/<CODE>` for the default BitChord server,
 * or `<custom server>/invite/<CODE>` when hosting on a custom server.
 */
export function inviteUrl(code: string, customServer: string | null): string {
  const normalizedCode = code.toUpperCase();
  const base = (customServer?.trim() || config.partyServerUrl?.trim() || '').replace(/\/+$/, '');
  if (!base || isBitChordDefaultServer(base)) {
    return `${INVITE_ORIGIN}/${normalizedCode}`;
  }
  return `${base}/invite/${normalizedCode}`;
}
