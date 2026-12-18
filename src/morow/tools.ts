export type LinkCheckReason =
  'punycode'
  | 'ip'
  | 'dangerousExtension'
  | 'shortener'
  | 'userInfo'
  | 'insecure'
  | 'manySubdomains'
  | 'suspiciousExtension'
  | 'suspiciousTld';

export type LinkCheckResult = {
  score: number;
  reasons: LinkCheckReason[];
  url: string;
};

export type ParsedProxyLink = {
  kind: string;
  host: string;
  port?: string;
  name?: string;
  extra?: string;
};

const INVISIBLE_CHARS_RE = /[\u00AD\u034F\u061C\u115F\u1160\u17B4\u17B5\u180B-\u180E\u200B-\u200F\u202A-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0]/;
const COMBINING_MARK_RE = /\p{M}/u;
const MAX_COMBINING_MARKS = 3;
const TRACKING_PARAMS_RE = /^(utm_[a-z0-9_-]+|fbclid|gclid|dclid|yclid|msclkid|mc_cid|mc_eid|igshid|twclid|_hsenc|_hsmi|vero_id|oly_enc_id|vmcid|sr_share)$/i;
const TRACKER_DOMAINS = [
  'google-analytics.com',
  'googletagmanager.com',
  'doubleclick.net',
  'googlesyndication.com',
  'googleadservices.com',
  'adservice.google.com',
  'mc.yandex.ru',
  'metrika.yandex.ru',
  'hotjar.com',
  'clarity.ms',
  'scorecardresearch.com',
  'quantserve.com',
  'taboola.com',
  'outbrain.com',
  'amplitude.com',
  'mixpanel.com',
  'segment.io',
  'branch.io',
  'adjust.com',
  'appsflyer.com',
  'kochava.com',
  'analytics.tiktok.com',
  'snap.licdn.com',
  'ct.pinterest.com',
  'pixel.facebook.com',
  'px.ads.linkedin.com',
  'top-fwz1.mail.ru',
];
const TRACKER_PATHS: Record<string, string[]> = {
  'facebook.com': ['/tr'],
  'yandex.ru': ['/metrika'],
};
const URL_SHORTENERS = [
  'bit.ly', 'tinyurl.com', 't.co', 'goo.gl', 'is.gd', 'v.gd', 'cutt.ly', 'rb.gy', 'shorturl.at', 'clck.ru',
  'surl.li', 'tiny.cc', 'ow.ly', 'buff.ly', 'rebrand.ly', 't.ly', 'cutt.ly', 'rb.gy', 'short.io',
];
const DANGEROUS_EXTENSIONS = [
  'exe', 'apk', 'bat', 'cmd', 'scr', 'msi', 'ps1', 'vbs', 'jar', 'com', 'pif', 'reg', 'hta', 'dll',
];
const SUSPICIOUS_EXTENSIONS = ['zip', 'rar', '7z', 'js', 'vbe', 'jse', 'wsf', 'lnk', 'iso', 'img'];
const SUSPICIOUS_TLDS = [
  'zip', 'mov', 'top', 'xyz', 'click', 'link', 'work', 'gq', 'tk', 'ml', 'cf', 'ga', 'icu', 'cam', 'rest',
  'monster', 'quest', 'lol', 'buzz', 'sbs', 'cyou', 'bond', 'autos', 'boats', 'homes', 'motorcycles', 'yachts',
];

export function cleanText(input: string) {
  let result = '';
  let combiningCount = 0;

  for (const char of input) {
    if (INVISIBLE_CHARS_RE.test(char)) {
      continue;
    }

    if (COMBINING_MARK_RE.test(char)) {
      combiningCount += 1;
      if (combiningCount > MAX_COMBINING_MARKS) continue;
    } else {
      combiningCount = 0;
    }

    result += char;
  }

  return result;
}

export function isTrackingParam(name: string) {
  return TRACKING_PARAMS_RE.test(name);
}

export function cleanTrackingParams(url: string) {
  let parsedUrl: URL;
  try {
    parsedUrl = new URL(url);
  } catch {
    return url;
  }

  const keys = Array.from(parsedUrl.searchParams.keys());
  let changed = false;
  keys.forEach((key) => {
    if (isTrackingParam(key)) {
      parsedUrl.searchParams.delete(key);
      changed = true;
    }
  });

  return changed ? parsedUrl.toString() : url;
}

export function isTrackerUrl(url: string) {
  let parsedUrl: URL;
  try {
    parsedUrl = new URL(url);
  } catch {
    return false;
  }

  const host = parsedUrl.hostname.toLowerCase();
  if (TRACKER_DOMAINS.some((domain) => host === domain || host.endsWith(`.${domain}`))) {
    return true;
  }

  const paths = TRACKER_PATHS[host];
  return Boolean(paths?.some((path) => parsedUrl.pathname.toLowerCase().startsWith(path)));
}

export function analyzeLink(input: string): LinkCheckResult | undefined {
  const trimmed = input.trim();
  if (!trimmed) return undefined;

  let parsedUrl: URL;
  try {
    parsedUrl = new URL(trimmed.includes('://') ? trimmed : `https://${trimmed}`);
  } catch {
    return undefined;
  }

  const host = parsedUrl.hostname.toLowerCase();
  const path = parsedUrl.pathname.toLowerCase();
  const extension = path.split('.').pop() || '';
  const reasons: LinkCheckReason[] = [];

  if (host.includes('xn--')) reasons.push('punycode');
  if (/^(\d{1,3}\.){3}\d{1,3}$/.test(host) || host.includes(':')) reasons.push('ip');
  if (DANGEROUS_EXTENSIONS.includes(extension)) reasons.push('dangerousExtension');
  if (SUSPICIOUS_EXTENSIONS.includes(extension)) reasons.push('suspiciousExtension');
  if (URL_SHORTENERS.includes(host) || URL_SHORTENERS.some((shortener) => host.endsWith(`.${shortener}`))) {
    reasons.push('shortener');
  }
  if (parsedUrl.username || parsedUrl.password) reasons.push('userInfo');
  if (parsedUrl.protocol === 'http:') reasons.push('insecure');
  if (host.split('.').length > 4) reasons.push('manySubdomains');
  if (SUSPICIOUS_TLDS.includes(host.split('.').pop() || '')) reasons.push('suspiciousTld');

  const score = Math.min(100, reasons.reduce((total, reason) => total + reasonScore(reason), 0));

  return { score, reasons, url: parsedUrl.toString() };
}

function reasonScore(reason: LinkCheckReason) {
  switch (reason) {
    case 'punycode':
      return 35;
    case 'ip':
      return 30;
    case 'dangerousExtension':
      return 35;
    case 'shortener':
      return 20;
    case 'userInfo':
      return 15;
    case 'insecure':
      return 10;
    case 'manySubdomains':
      return 10;
    case 'suspiciousExtension':
      return 15;
    case 'suspiciousTld':
      return 15;
    default:
      return 0;
  }
}

export function parseProxyLink(input: string): ParsedProxyLink | undefined {
  const trimmed = input.trim();
  if (!trimmed) return undefined;

  if (/^tg:\/\/proxy\?/i.test(trimmed)) {
    return parseTelegramProxyUrl(trimmed);
  }

  if (/^https?:\/\/(t\.me|telegram\.me|telegram\.dog)\/(proxy|socks)/i.test(trimmed)) {
    const parsed = parseTelegramProxyUrl(trimmed);
    if (parsed) return parsed;
  }

  if (/^ss:\/\//i.test(trimmed)) {
    return parseShadowsocksLink(trimmed);
  }

  let parsedUrl: URL;
  try {
    parsedUrl = new URL(trimmed);
  } catch {
    return undefined;
  }

  const protocol = parsedUrl.protocol.replace(':', '').toLowerCase();
  if (!protocol || !parsedUrl.hostname) return undefined;

  const name = parsedUrl.hash ? decodeURIComponent(parsedUrl.hash.slice(1)) : undefined;
  const credentials = parsedUrl.username || parsedUrl.password
    ? `${decodeURIComponent(parsedUrl.username)}${parsedUrl.password ? `:${decodeURIComponent(parsedUrl.password)}` : ''}`
    : undefined;

  return {
    kind: protocol,
    host: parsedUrl.hostname,
    port: parsedUrl.port || undefined,
    name: name || undefined,
    extra: credentials as string | undefined,
  };
}

function parseTelegramProxyUrl(input: string) {
  let parsedUrl: URL;
  try {
    parsedUrl = new URL(input);
  } catch {
    return undefined;
  }

  const host = parsedUrl.searchParams.get('server') || '';
  const port = parsedUrl.searchParams.get('port') || undefined;
  const secret = parsedUrl.searchParams.get('secret') || undefined;
  if (!host) return undefined;

  const isSocks = parsedUrl.pathname.toLowerCase().includes('socks');
  const user = parsedUrl.searchParams.get('user');
  const pass = parsedUrl.searchParams.get('pass');
  const credentials = user ? `${user}${pass ? `:${pass}` : ''}` : undefined;

  return {
    kind: isSocks ? 'tg-socks' : 'tg-proxy',
    host,
    port,
    name: undefined,
    extra: secret ? `secret: ${secret}` : credentials,
  };
}

function parseShadowsocksLink(input: string) {
  const withoutScheme = input.replace(/^ss:\/\//i, '');
  const [body, hash] = withoutScheme.split('#');
  const withoutQuery = body.split('?')[0];
  let hostAndPort = withoutQuery;
  let credentials: string | undefined;

  if (withoutQuery.includes('@')) {
    const atIndex = withoutQuery.lastIndexOf('@');
    credentials = safeDecodeBase64(withoutQuery.slice(0, atIndex));
    hostAndPort = withoutQuery.slice(atIndex + 1);
  } else {
    const decoded = safeDecodeBase64(withoutQuery);
    const atIndex = decoded.lastIndexOf('@');
    if (atIndex === -1) return undefined;

    credentials = decoded.slice(0, atIndex);
    hostAndPort = decoded.slice(atIndex + 1);
  }

  const separatorIndex = hostAndPort.lastIndexOf(':');
  if (separatorIndex === -1) return undefined;

  return {
    kind: 'ss',
    host: hostAndPort.slice(0, separatorIndex),
    port: hostAndPort.slice(separatorIndex + 1) || undefined,
    name: hash ? decodeURIComponent(hash) : undefined,
    extra: credentials,
  };
}

function safeDecodeBase64(value: string) {
  try {
    const normalized = value.replace(/-/g, '+').replace(/_/g, '/');
    return decodeBase64Utf8(normalized);
  } catch {
    return value;
  }
}

export function generatePassword(length = 20) {
  const safeLength = Math.min(128, Math.max(8, Math.round(length)));
  const lower = 'abcdefghijklmnopqrstuvwxyz';
  const upper = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const digits = '0123456789';
  const symbols = '!@#$%^&*()-_=+[]{};:,.?';
  const alphabet = lower + upper + digits + symbols;
  const randomValues = new Uint32Array(safeLength);
  crypto.getRandomValues(randomValues);

  let result = '';
  for (let i = 0; i < safeLength; i++) {
    result += alphabet[randomValues[i] % alphabet.length];
  }

  return result;
}

export function generateUuid() {
  if (typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }

  const values = new Uint8Array(16);
  crypto.getRandomValues(values);
  values[6] = (values[6] & 0x0f) | 0x40;
  values[8] = (values[8] & 0x3f) | 0x80;
  const hex = Array.from(values, (value) => value.toString(16).padStart(2, '0')).join('');
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

export function encodeBase64(text: string) {
  const bytes = new TextEncoder().encode(text);
  let binary = '';
  bytes.forEach((byte) => {
    binary += String.fromCharCode(byte);
  });
  return btoa(binary);
}

export function decodeBase64Utf8(text: string) {
  const binary = atob(text.replace(/\s+/g, ''));
  const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

export function encodeUrl(text: string) {
  return encodeURIComponent(text);
}

export function decodeUrl(text: string) {
  return decodeURIComponent(text);
}
