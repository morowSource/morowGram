import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { TELEGRAM_LOGO_PATHS } from './telegramLogoPath.mjs';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const VARIANTS_PATH = join(REPO_ROOT, 'src', 'morow', 'iconVariants.json');
const PUBLIC_ICONS_DIR = join(REPO_ROOT, 'public', 'morow-icons');
const DEFAULT_ICON_ID = 'morow';

const variants = JSON.parse(readFileSync(VARIANTS_PATH, 'utf8'));

function buildPlaneMarkup(foreground) {
  return TELEGRAM_LOGO_PATHS.map(({ data, opacity }) => (
    `<path d="${data}" fill="${foreground}" fill-opacity="${opacity}"/>`
  )).join('\n');
}

function buildIconSvg(variant, { rounded = true, unread = false } = {}) {
  const [startColor, endColor] = variant.colors;
  const rect = rounded
    ? '<rect width="512" height="512" rx="112" fill="url(#bg)"/>'
    : '<rect width="512" height="512" fill="url(#bg)"/>';
  const unreadBadge = unread
    ? '<circle cx="430" cy="82" r="58" fill="#FF3B30" stroke="#FFFFFF" stroke-width="18"/>'
    : '';

  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<defs>
<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
<stop offset="0" stop-color="${startColor}"/>
<stop offset="1" stop-color="${endColor}"/>
</linearGradient>
</defs>
${rect}
<circle cx="410" cy="88" r="210" fill="#FFFFFF" opacity="0.1"/>
<g transform="translate(14.1 24.9) scale(1.9)">
${buildPlaneMarkup(variant.foreground)}
</g>
${unreadBadge}
</svg>
`;
}

mkdirSync(PUBLIC_ICONS_DIR, { recursive: true });

for (const variant of variants) {
  writeFileSync(join(PUBLIC_ICONS_DIR, `${variant.id}.svg`), buildIconSvg(variant));
}

const defaultVariant = variants.find(({ id }) => id === DEFAULT_ICON_ID) || variants[0];
writeFileSync(join(REPO_ROOT, 'public', 'favicon.svg'), buildIconSvg(defaultVariant));
writeFileSync(join(REPO_ROOT, 'public', 'favicon-unread.svg'), buildIconSvg(defaultVariant, { unread: true }));
writeFileSync(join(REPO_ROOT, 'public', 'icon-maskable-dev.svg'), buildIconSvg(defaultVariant, { rounded: false }));

console.log(`Generated ${variants.length} morowGram icon variants`);
