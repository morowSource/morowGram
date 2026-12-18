import { memo, useState } from '../../../../lib/teact/teact';
import { getActions, withGlobal } from '../../../../global';

import type { MorowCustomTheme, MorowSettings } from '../../../../morow/settings';

import { selectSharedSettings } from '../../../../global/selectors/sharedState';
import { DEFAULT_MOROW_THEME_ID } from '../../../../morow/settings';
import { MOROW_THEME_PRESETS, getMorowThemeName } from '../../../../morow/themes';
import { validateHexColor } from '../../../../util/themeStyle';

import useHistoryBack from '../../../../hooks/useHistoryBack';
import useMorowLang from '../../../../hooks/useMorowLang';

import Island, { IslandTitle } from '../../../gili/layout/Island';
import Button from '../../../ui/Button';

type OwnProps = {
  isActive?: boolean;
  onReset: () => void;
};

type StateProps = {
  morow: MorowSettings;
};

const MorowThemes = ({
  isActive,
  onReset,
  morow,
}: OwnProps & StateProps) => {
  const { setMorowSettingOption } = getActions();
  const t = useMorowLang();

  const [name, setName] = useState('');
  const [accent, setAccent] = useState('#3D6BE0');
  const [outgoing, setOutgoing] = useState('#E1FFC7');
  const [transferText, setTransferText] = useState('');
  const [message, setMessage] = useState<{ type: 'error' | 'success'; text: string } | undefined>();

  useHistoryBack({
    isActive,
    onBack: onReset,
  });

  const applyTheme = (themeId: string) => {
    setMorowSettingOption({ themeId });
    setMessage({ type: 'success', text: t('themeApplied') });
  };

  const handleSaveTheme = () => {
    const trimmedName = name.trim();
    if (!trimmedName || !validateHexColor(accent) || !validateHexColor(outgoing)) {
      setMessage({ type: 'error', text: t('themeError') });
      return;
    }

    const customTheme: MorowCustomTheme = {
      id: `morow-custom-${Date.now()}`,
      name: trimmedName,
      accent,
      outgoing,
    };
    const nextThemes = [...morow.customThemes, customTheme];
    setMorowSettingOption({
      customThemes: nextThemes,
      themeId: customTheme.id,
    });
    setName('');
    setMessage({ type: 'success', text: t('themeApplied') });
  };

  const handleDeleteTheme = (themeId: string) => {
    const nextThemes = morow.customThemes.filter((theme) => theme.id !== themeId);
    setMorowSettingOption({
      customThemes: nextThemes,
      themeId: morow.themeId === themeId ? DEFAULT_MOROW_THEME_ID : morow.themeId,
    });
  };

  const handleExportThemes = () => {
    setTransferText(JSON.stringify({
      themeId: morow.themeId,
      customThemes: morow.customThemes,
    }, undefined, 2));
  };

  const handleImportThemes = () => {
    try {
      const parsed = JSON.parse(transferText) as {
        themeId?: unknown;
        customThemes?: unknown;
        name?: unknown;
        accent?: unknown;
        outgoing?: unknown;
      };
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        throw new Error('Invalid theme JSON');
      }

      let incomingThemes: MorowCustomTheme[] = [];
      if (Array.isArray(parsed.customThemes)) {
        incomingThemes = parsed.customThemes
          .map((theme) => sanitizeImportedTheme(theme))
          .filter((theme): theme is MorowCustomTheme => Boolean(theme));
      } else if (typeof parsed.name === 'string' && typeof parsed.accent === 'string') {
        const theme = sanitizeImportedTheme(parsed);
        if (theme) incomingThemes = [theme];
      }

      if (!incomingThemes.length && !parsed.themeId) {
        throw new Error('No themes found');
      }

      const mergedThemes = [...morow.customThemes];
      incomingThemes.forEach((theme) => {
        const existingIndex = mergedThemes.findIndex((existing) => existing.id === theme.id);
        if (existingIndex === -1) {
          mergedThemes.push(theme);
        } else {
          mergedThemes[existingIndex] = theme;
        }
      });

      const importedThemeId = typeof parsed.themeId === 'string' ? parsed.themeId : undefined;
      const isKnownThemeId = importedThemeId === DEFAULT_MOROW_THEME_ID
        || MOROW_THEME_PRESETS.some((preset) => preset.id === importedThemeId)
        || mergedThemes.some((theme) => theme.id === importedThemeId);
      const nextThemeId = (isKnownThemeId ? importedThemeId : morow.themeId) || morow.themeId;

      setMorowSettingOption({
        customThemes: mergedThemes,
        themeId: nextThemeId,
      });
      setMessage({ type: 'success', text: t('themeImportSuccess') });
    } catch {
      setMessage({ type: 'error', text: t('themeError') });
    }
  };

  function renderThemeOption(id: string, title: string, accentColor: string, description?: string) {
    const isSelected = morow.themeId === id;
    return (
      <button
        key={id}
        type="button"
        className={`morow-theme-option${isSelected ? ' is-active' : ''}`}
        onClick={() => applyTheme(id)}
      >
        <span
          className="morow-theme-option__swatch"
          style={
            id === DEFAULT_MOROW_THEME_ID
              ? 'background: var(--color-primary)'
              : `background: linear-gradient(135deg, ${accentColor}, #111111)`
          }
        />
        <span className="morow-theme-option__name">
          {title}
          {description && <span className="morow-section-description">{description}</span>}
        </span>
        {isSelected && <span className="morow-theme-option__check">✓</span>}
      </button>
    );
  }

  return (
    <div className="settings-content custom-scroll">
      <IslandTitle>{t('themesTitle')}</IslandTitle>
      <p className="morow-section-description">
        {t('themesRowDesc')}
      </p>

      <Island>
        <div className="morow-theme-list">
          {renderThemeOption(DEFAULT_MOROW_THEME_ID, t('themeDefault'), '', t('themeDefaultDesc'))}
          {MOROW_THEME_PRESETS.map((preset) => (
            renderThemeOption(preset.id, preset.name, preset.accent)
          ))}
        </div>
      </Island>

      <IslandTitle>{t('themeCustom')}</IslandTitle>
      <Island>
        <div className="morow-theme-list">
          {morow.customThemes.length ? morow.customThemes.map((theme) => (
            <div key={theme.id} className={`morow-theme-option${morow.themeId === theme.id ? ' is-active' : ''}`}>
              <button
                type="button"
                className="morow-theme-option__apply"
                onClick={() => applyTheme(theme.id)}
                style="display: flex; flex: 1; align-items: center; gap: 0.75rem; border: 0; background: transparent; color: inherit; font: inherit; text-align: start; cursor: pointer;"
              >
                <span
                  className="morow-theme-option__swatch"
                  style={`background: linear-gradient(135deg, ${theme.accent}, ${theme.outgoing || '#111111'})`}
                />
                <span className="morow-theme-option__name">{theme.name}</span>
                {morow.themeId === theme.id && <span className="morow-theme-option__check">✓</span>}
              </button>
              <Button
                size="tiny"
                color="danger"
                onClick={() => handleDeleteTheme(theme.id)}
              >
                {t('themeDelete')}
              </Button>
            </div>
          )) : (
            <p className="morow-tool-hint">{t('themeNoCustom')}</p>
          )}
        </div>
      </Island>

      <IslandTitle>{t('themeEditorTitle')}</IslandTitle>
      <Island>
        <div className="morow-field">
          <label className="morow-field__label" htmlFor="morow-theme-name">{t('themeNamePlaceholder')}</label>
          <input
            id="morow-theme-name"
            className="morow-input"
            value={name}
            onInput={(e) => setName(e.currentTarget.value)}
            placeholder={t('themeNamePlaceholder')}
          />
        </div>
        <div className="morow-field">
          <label className="morow-field__label" htmlFor="morow-theme-accent">{t('themeAccent')}</label>
          <input
            id="morow-theme-accent"
            className="morow-color-input"
            type="color"
            value={accent}
            onInput={(e) => setAccent(e.currentTarget.value)}
          />
        </div>
        <div className="morow-field">
          <label className="morow-field__label" htmlFor="morow-theme-outgoing">{t('themeOutgoing')}</label>
          <input
            id="morow-theme-outgoing"
            className="morow-color-input"
            type="color"
            value={outgoing}
            onInput={(e) => setOutgoing(e.currentTarget.value)}
          />
        </div>
        <div className="morow-inline-actions morow-inline-actions--padded">
          <Button size="smaller" color="primary" onClick={handleSaveTheme}>
            {t('themeSave')}
          </Button>
        </div>
      </Island>

      <IslandTitle>{t('themeImportTitle')}</IslandTitle>
      <Island>
        <div className="morow-field">
          <textarea
            className="morow-textarea"
            value={transferText}
            onInput={(e) => setTransferText(e.currentTarget.value)}
            placeholder={t('themeImportPlaceholder')}
            spellCheck={false}
          />
        </div>
        <div className="morow-inline-actions morow-inline-actions--padded">
          <Button size="smaller" color="secondary" onClick={handleExportThemes}>
            {t('themeExport')}
          </Button>
          <Button size="smaller" color="primary" onClick={handleImportThemes}>
            {t('themeImport')}
          </Button>
        </div>
      </Island>

      {message && (
        <div className={message.type === 'error' ? 'morow-tool-error' : 'morow-tool-success'}>
          {message.text}
        </div>
      )}
      <div className="morow-footer-note">{t('themeApplied')}: {getMorowThemeName(morow)}</div>
    </div>
  );
};

function sanitizeImportedTheme(value: unknown): MorowCustomTheme | undefined {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return undefined;
  const candidate = value as Record<string, unknown>;
  if (typeof candidate.name !== 'string' || !validateHexColor(candidate.accent)) return undefined;

  const outgoing = validateHexColor(candidate.outgoing) ? candidate.outgoing : undefined;
  return {
    id: typeof candidate.id === 'string' && candidate.id ? candidate.id : `morow-custom-${Date.now()}-${Math.random()}`,
    name: candidate.name,
    accent: candidate.accent,
    outgoing,
  };
}

export default memo(withGlobal<OwnProps>(
  (global): Complete<StateProps> => ({
    morow: selectSharedSettings(global).morow,
  }),
)(MorowThemes));
