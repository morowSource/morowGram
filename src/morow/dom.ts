import type { MorowIconId, MorowSettings } from './settings';

import { getGlobal } from '../global';
import { selectSharedSettings } from '../global/selectors/sharedState';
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

let isPasteHandlerInstalled = false;

export function applyMorowSettings(settings: MorowSettings) {
  const root = document.documentElement;
  Object.entries(CLASS_TO_SETTING).forEach(([className, settingName]) => {
    root.classList.toggle(className, Boolean(settings[settingName]));
  });

  applyMorowFavicon(settings.iconId);
  syncMorowNativeIcon(settings.iconId);
}

export function applyMorowFavicon(iconId: MorowIconId) {
  const variant = getMorowIconVariant(iconId);
  const iconLink = document.querySelector<HTMLLinkElement>('link[rel="icon"][type="image/svg+xml"]');
  if (iconLink) {
    iconLink.href = `./morow-icons/${variant.asset}.svg`;
  }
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
  if (isPasteHandlerInstalled) return;
  isPasteHandlerInstalled = true;

  document.addEventListener('paste', handlePaste, true);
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
