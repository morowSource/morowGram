export type MorowReadProtectionMode = 'off' | 'all' | 'selected';

export type MorowIconId = 'morow' | 'night' | 'gold' | 'coral';

export interface MorowCustomTheme {
  id: string;
  name: string;
  accent: string;
  outgoing?: string;
}

export interface MorowSettings {
  localPremium: boolean;
  hideSponsored: boolean;
  readProtection: MorowReadProtectionMode;
  protectedChatIds: string[];
  readReceiptDelaySeconds: number;
  keepDeleted: boolean;
  keepEdited: boolean;
  cleanLinks: boolean;
  blockTrackers: boolean;
  confirmExternalLinks: boolean;
  autoCleanPaste: boolean;
  compactChats: boolean;
  squareAvatars: boolean;
  hideChatAvatars: boolean;
  hideOnline: boolean;
  hideStories: boolean;
  hideBadges: boolean;
  hideFolderTabs: boolean;
  monoFont: boolean;
  boldMessages: boolean;
  uppercaseSenderNames: boolean;
  underlineLinks: boolean;
  blurMedia: boolean;
  hideOwnMessages: boolean;
  hideReactions: boolean;
  themeId: string;
  customThemes: MorowCustomTheme[];
  iconId: MorowIconId;
}

export const DEFAULT_MOROW_THEME_ID = 'default';
export const MOROW_SETTINGS_VERSION = 1;

export function createDefaultMorowSettings(): MorowSettings {
  return {
    localPremium: false,
    hideSponsored: false,
    readProtection: 'off',
    protectedChatIds: [],
    readReceiptDelaySeconds: 0,
    keepDeleted: false,
    keepEdited: false,
    cleanLinks: false,
    blockTrackers: false,
    confirmExternalLinks: false,
    autoCleanPaste: false,
    compactChats: false,
    squareAvatars: false,
    hideChatAvatars: false,
    hideOnline: false,
    hideStories: false,
    hideBadges: false,
    hideFolderTabs: false,
    monoFont: false,
    boldMessages: false,
    uppercaseSenderNames: false,
    underlineLinks: false,
    blurMedia: false,
    hideOwnMessages: false,
    hideReactions: false,
    themeId: DEFAULT_MOROW_THEME_ID,
    customThemes: [],
    iconId: 'morow',
  };
}

export function normalizeMorowSettings(value: Partial<MorowSettings> | undefined): MorowSettings {
  const defaults = createDefaultMorowSettings();
  if (!value || typeof value !== 'object') {
    return defaults;
  }

  return {
    ...defaults,
    ...value,
    protectedChatIds: Array.isArray(value.protectedChatIds) ? value.protectedChatIds : defaults.protectedChatIds,
    customThemes: Array.isArray(value.customThemes) ? value.customThemes : defaults.customThemes,
  };
}
