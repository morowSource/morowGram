import { memo } from '../../../../lib/teact/teact';
import { getActions } from '../../../../global';

import { MOROW_APP_NAME, MOROW_GITHUB_URL, MOROW_TELEGRAM_URL } from '../../../../morow/constants';

import useHistoryBack from '../../../../hooks/useHistoryBack';
import useMorowLang from '../../../../hooks/useMorowLang';

import Island from '../../../gili/layout/Island';
import Row, { RowDividerInset, RowIcon } from '../../../gili/layout/Row';

type OwnProps = {
  isActive?: boolean;
  onReset: () => void;
};

const MorowAbout = ({
  isActive,
  onReset,
}: OwnProps) => {
  const { openUrl } = getActions();
  const t = useMorowLang();

  useHistoryBack({
    isActive,
    onBack: onReset,
  });

  return (
    <div className="settings-content custom-scroll">
      <div className="morow-about">
        <img className="morow-about__logo" src="./morow-icons/morow.svg" alt="" draggable={false} />
        <div className="morow-about__title">{MOROW_APP_NAME}</div>
        <div className="morow-about__version">{t('aboutVersion', { version: APP_VERSION, build: APP_BUILD })}</div>
        <p className="morow-about__text">{t('aboutDescription')}</p>
      </div>

      <Island>
        <Row
          before={<RowIcon name="code" color="blue" />}
          title={t('aboutGithub')}
          dividerInset={RowDividerInset.IconCompact}
          onClick={() => openUrl({ url: MOROW_GITHUB_URL })}
        />
        <Row
          before={<RowIcon name="link" color="green" />}
          title={t('aboutTelegram')}
          dividerInset={RowDividerInset.IconCompact}
          onClick={() => openUrl({ url: MOROW_TELEGRAM_URL })}
        />
      </Island>

      <div className="morow-footer-note">{t('aboutDisclaimer')}</div>
    </div>
  );
};

export default memo(MorowAbout);