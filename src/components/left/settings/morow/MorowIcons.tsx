import { memo, useEffect } from '../../../../lib/teact/teact';
import { getActions, withGlobal } from '../../../../global';

import type { MorowIconId } from '../../../../morow/settings';

import { selectSharedSettings } from '../../../../global/selectors/sharedState';
import { MOROW_ICON_VARIANTS } from '../../../../morow/icons';
import { IS_TAURI } from '../../../../util/browser/globalEnvironment';
import { IS_ANDROID } from '../../../../util/browser/windowEnvironment';

import useHistoryBack from '../../../../hooks/useHistoryBack';
import useMorowLang from '../../../../hooks/useMorowLang';

import Island, { IslandTitle } from '../../../gili/layout/Island';

type OwnProps = {
  isActive?: boolean;
  onReset: () => void;
};

type StateProps = {
  iconId: MorowIconId;
};

const ICON_NAME_KEYS: Record<MorowIconId, string> = {
  morow: 'iconMorow',
  night: 'iconNight',
  gold: 'iconGold',
  coral: 'iconCoral',
};

const MorowIcons = ({
  isActive,
  onReset,
  iconId,
}: OwnProps & StateProps) => {
  const { setMorowSettingOption } = getActions();
  const t = useMorowLang();

  useHistoryBack({
    isActive,
    onBack: onReset,
  });

  useEffect(() => {
    const currentIcon = window.MorowAndroid?.getIcon() as MorowIconId | undefined;
    if (currentIcon && currentIcon !== iconId && MOROW_ICON_VARIANTS.some((variant) => variant.id === currentIcon)) {
      setMorowSettingOption({ iconId: currentIcon });
    }
  }, []);

  return (
    <div className="settings-content custom-scroll">
      <IslandTitle>{t('iconsTitle')}</IslandTitle>
      <p className="morow-section-description">{t('iconsDesc')}</p>
      {!(IS_TAURI && IS_ANDROID && window.MorowAndroid) && (
        <p className="morow-tool-hint">{t('iconsAndroidUnavailable')}</p>
      )}
      <Island>
        <div className="morow-icon-grid">
          {MOROW_ICON_VARIANTS.map((variant) => {
            const isActiveIcon = variant.id === iconId;
            return (
              <button
                key={variant.id}
                type="button"
                className={`morow-icon-card${isActiveIcon ? ' is-active' : ''}`}
                onClick={() => setMorowSettingOption({ iconId: variant.id })}
              >
                <img
                  className="morow-icon-card__image"
                  src={`./morow-icons/${variant.asset}.svg`}
                  alt=""
                  draggable={false}
                />
                <span className="morow-icon-card__name">{t(ICON_NAME_KEYS[variant.id])}</span>
                <span className="morow-icon-card__check">
                  {isActiveIcon ? t('iconSelected') : variant.name}
                </span>
              </button>
            );
          })}
        </div>
      </Island>
    </div>
  );
};

export default memo(withGlobal<OwnProps>(
  (global): Complete<StateProps> => ({
    iconId: selectSharedSettings(global).morow.iconId,
  }),
)(MorowIcons));
