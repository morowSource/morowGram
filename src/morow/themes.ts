import type { ApiBaseTheme, ApiThemeSettings } from '../api/types';
import type { ThemeKey } from '../types';
import type { MorowCustomTheme, MorowSettings } from './settings';
import type { ThemePalette } from '../util/theme';

import { buildThemePalette } from '../util/theme';
import { DEFAULT_MOROW_THEME_ID } from './settings';

export type MorowThemePreset = {
  id: string;
  name: string;
  accent: string;
  lightBaseTheme?: ApiBaseTheme;
  darkBaseTheme?: ApiBaseTheme;
};

export const MOROW_THEME_PRESETS: MorowThemePreset[] = [
  { id: 'morow-blue', name: 'Morow Ocean', accent: '#3D6BE0' },
  { id: 'morow-violet', name: 'Morow Violet', accent: '#8774E1' },
  { id: 'morow-green', name: 'Morow Forest', accent: '#2EAD6B' },
  { id: 'morow-orange', name: 'Morow Sunset', accent: '#E8890C' },
  { id: 'morow-pink', name: 'Morow Blossom', accent: '#E56B9C' },
  { id: 'morow-red', name: 'Morow Ruby', accent: '#D95555' },
  { id: 'morow-teal', name: 'Morow Lagoon', accent: '#0FA3A3' },
  { id: 'morow-indigo', name: 'Morow Indigo', accent: '#5B5FEF' },
  { id: 'morow-gold', name: 'Morow Amber', accent: '#C9A227' },
  {
    id: 'morow-tinted',
    name: 'Morow Tinted',
    accent: '#7C5CFF',
    lightBaseTheme: 'tinted',
    darkBaseTheme: 'tinted',
  },
];

export function getMorowThemeById(id: string, customThemes: MorowCustomTheme[]) {
  if (id === DEFAULT_MOROW_THEME_ID) return undefined;
  const preset = MOROW_THEME_PRESETS.find((candidate) => candidate.id === id);
  if (preset) return preset;
  return customThemes.find((candidate) => candidate.id === id);
}

export function getMorowThemeName(morow: MorowSettings) {
  if (morow.themeId === DEFAULT_MOROW_THEME_ID) return 'morowGram Classic';
  return getMorowThemeById(morow.themeId, morow.customThemes)?.name || 'morowGram Classic';
}

export function buildMorowThemePalette(theme: ThemeKey, morow: MorowSettings): ThemePalette | undefined {
  if (morow.themeId === DEFAULT_MOROW_THEME_ID) return undefined;

  const preset = MOROW_THEME_PRESETS.find((candidate) => candidate.id === morow.themeId);
  const custom = morow.customThemes.find((candidate) => candidate.id === morow.themeId);
  const themeConfig = preset || custom;
  if (!themeConfig) return undefined;

  const isDark = theme === 'dark';
  const settings: ApiThemeSettings = {
    baseTheme: preset
      ? (isDark ? preset.darkBaseTheme || 'night' : preset.lightBaseTheme || 'day')
      : (isDark ? 'night' : 'day'),
    accentColor: themeConfig.accent,
    outgoingColors: custom?.outgoing ? [custom.outgoing] : undefined,
  };

  return buildThemePalette(theme, settings);
}

export function buildMorowThemeOverrides(theme: ThemeKey, morow: MorowSettings) {
  return buildMorowThemePalette(theme, morow)?.variables;
}