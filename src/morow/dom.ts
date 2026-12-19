import type { MorowIconId, MorowSettings } from './settings';

import { getGlobal } from '../global';
import { selectSharedSettings } from '../global/selectors/sharedState';
import { IS_ANDROID } from '../util/browser/windowEnvironment';
import { getMorowIconVariant } from './icons';
import { cleanText } from './tools';

const CLASS_TO_SETTING: Record<string, keyof MorowSettings> = {
  'morow-compact-chats': 'compactChats',
  'morow-square-avatars': 'squareAvatars',
  'morow-hide-chat-avatars': 'hideChatAvatars',
  'morow-hide-online': 'hideOnline',
  'morow-hide-stories': 'hideStories',
  'morow-hide-badges': 'hideBadges',
  'morow-hide-folder-tabs': 'hideFolderTabs',
  'morow-mono-font': 'monoFont',
  'morow-bold-messages': 'boldMessages',
  'morow-uppercase-sender-names': 'uppercaseSenderNames',
  'morow-underline-links': 'underlineLinks',
  'morow-blur-media': 'blurMedia',
  'morow-hide-own-messages': 'hideOwnMessages',
  'morow-hide-reactions': 'hideReactions',
};

const SAFE_AREA_STYLE_VARS = [
  '--safe-area-top',
  '--safe-area-right',
  '--safe-area-bottom',
  '--safe-area-left',
] as const;
const SCROLL_IDLE_DELAY_MS = 180;

let isPasteHandlerInstalled = false;
let isSafeAreaListenersInstalled = false;
let isScrollPerformanceListenerInstalled = false;
let scrollIdleTimeout: number | undefined;

export function applyMorowSettings(settings: MorowSettings) {
  const root = document.documentElement;
  Object.entries(CLASS_TO_SETTING).forEach(([className, settingName]) => {
    root.classList.toggle(className, Boolean(settings[settingName]));
  });

  const iconId = getMorowIconVariant(settings.iconId).id;
  applyMorowFavicon(iconId);
  syncMorowNativeIcon(iconId);
}

export function applyMorowFavicon(iconId: MorowIconId) {
  const variant = getMorowIconVariant(iconId);
  const iconLink = document.querySelector<HTMLLinkElement>('link[rel="icon"][type="image/svg+xml"]');
  if (iconLink) {
    iconLink.href = `./morow-icons/${variant.asset}.svg`;
  }
}

export function applyMorowSafeAreaInsets(top: number, right: number, bottom: number, left: number) {
  const root = document.documentElement;
  const insets = [top, right, bottom, left];

  SAFE_AREA_STYLE_VARS.forEach((cssVar, index) => {
    const value = Number.isFinite(insets[index]) ? Math.max(0, insets[index]) : 0;
    root.style.setProperty(cssVar, `${value}px`);
  });
}

export function syncMorowNativeIcon(iconId: MorowIconId) {
  const bridge = window.MorowAndroid;
  if (!bridge) return;

  try {
    if (bridge.getIcon() !== iconId) {
      bridge.setIcon(iconId);
    }
  } catch {
    // Native icon switching must not break app startup
  }
}

export function setupMorowDom() {
  document.documentElement.classList.toggle('morow-android', IS_ANDROID);
  window.morowApplySafeAreaInsets = applyMorowSafeAreaInsets;
  syncMorowSafeAreaInsets();

  if (isSafeAreaListenersInstalled) return;
  isSafeAreaListenersInstalled = true;

  window.addEventListener('resize', syncMorowSafeAreaInsets);
  window.addEventListener('orientationchange', syncMorowSafeAreaInsets);

  syncMorowSystemBars();
  const themeObserver = new MutationObserver(syncMorowSystemBars);
  themeObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['class'],
  });

  if (IS_ANDROID && !isScrollPerformanceListenerInstalled) {
    isScrollPerformanceListenerInstalled = true;
    document.addEventListener('scroll', handleMorowScroll, { capture: true, passive: true });
  }

  if (isPasteHandlerInstalled) return;
  isPasteHandlerInstalled = true;

  document.addEventListener('paste', handlePaste, true);
}

function syncMorowSafeAreaInsets() {
  const bridge = window.MorowAndroid;
  if (!bridge?.getSafeAreaInsets) return;

  try {
    const insets = bridge.getSafeAreaInsets().split(',').map(Number);
    if (insets.length !== 4 || insets.some((value) => !Number.isFinite(value))) return;

    applyMorowSafeAreaInsets(insets[0], insets[1], insets[2], insets[3]);
  } catch {
    // Safe-area reads must not break app startup
  }
}

function handleMorowScroll() {
  document.body.classList.add('morow-scrolling');

  window.clearTimeout(scrollIdleTimeout);
  scrollIdleTimeout = window.setTimeout(() => {
    document.body.classList.remove('morow-scrolling');
    scrollIdleTimeout = undefined;
  }, SCROLL_IDLE_DELAY_MS);
}

function syncMorowSystemBars() {
  const bridge = window.MorowAndroid;
  if (!bridge?.setSystemBarAppearance) return;

  try {
    bridge.setSystemBarAppearance(document.documentElement.classList.contains('theme-dark'));
  } catch {
    // System bar appearance must not break app startup
  }
}

function handlePaste(event: ClipboardEvent) {
  const { morow } = selectSharedSettings(getGlobal());
  if (!morow.autoCleanPaste) return;

  const target = event.target as HTMLElement | null;
  if (!target) return;

  const isTextInput = target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
  const isEditable = isTextInput || Boolean(target.closest('[contenteditable="true"]'));
  if (!isEditable) return;

  const text = event.clipboardData?.getData('text/plain');
  if (!text) return;

  const cleaned = cleanText(text);
  if (cleaned === text) return;

  event.preventDefault();

  if (isTextInput) {
    const input = target as HTMLInputElement | HTMLTextAreaElement;
    const start = input.selectionStart ?? input.value.length;
    const end = input.selectionEnd ?? start;
    input.setRangeText(cleaned, start, end, 'end');
    input.dispatchEvent(new Event('input', { bubbles: true }));
    return;
  }

  document.execCommand('insertText', false, cleaned);
}
