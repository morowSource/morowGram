import { memo, useState } from '../../../../lib/teact/teact';
import { getActions, withGlobal } from '../../../../global';

import type { MorowSettings as MorowSettingsState } from '../../../../morow/settings';
import type { MorowToolId } from './MorowToolModal';
import type { IconName } from '../../../../types/icons';
import { SettingsScreens } from '../../../../types';

import { selectSharedSettings } from '../../../../global/selectors/sharedState';
import { getMorowIconVariant } from '../../../../morow/icons';
import { getMorowThemeName } from '../../../../morow/themes';

import useHistoryBack from '../../../../hooks/useHistoryBack';
import useMorowLang from '../../../../hooks/useMorowLang';

import Island, { IslandTitle } from '../../../gili/layout/Island';
import Row, { RowDividerInset, RowIcon } from '../../../gili/layout/Row';
import Checkbox from '../../../ui/Checkbox';
import MorowToolModal from './MorowToolModal';

type OwnProps = {
  isActive?: boolean;
  onReset: () => void;
};

type StateProps = {
  morow: MorowSettingsState;
};

const TOOL_ROWS: { id: MorowToolId; titleKey: string; icon: IconName }[] = [
  { id: 'cleanText', titleKey: 'cleanTextTool', icon: 'smile-filled' },
  { id: 'checkLink', titleKey: 'checkLinkTool', icon: 'link' },
  { id: 'proxyParser', titleKey: 'proxyParserTool', icon: 'web-filled' },
  { id: 'password', titleKey: 'passwordTool', icon: 'key' },
  { id: 'codec', titleKey: 'codecTool', icon: 'code' },
  { id: 'uuid', titleKey: 'uuidTool', icon: 'devices-filled' },
  { id: 'diagnostics', titleKey: 'diagnosticsTool', icon: 'bug' },
  { id: 'settingsJson', titleKey: 'settingsJsonTool', icon: 'settings-filled' },
  { id: 'reset', titleKey: 'resetTool', icon: 'delete' },
];

const MorowSettings = ({
  isActive,
  onReset,
  morow,
}: OwnProps & StateProps) => {
  const { openSettingsScreen, setMorowSettingOption } = getActions();
  const t = useMorowLang();

  const [activeTool, setActiveTool] = useState<MorowToolId | undefined>();

  useHistoryBack({
    isActive,
    onBack: onReset,
  });

  let unreadSubtitle = t('unreadRowDesc');
  if (morow.readProtection === 'all') {
    unreadSubtitle = t('unreadRowAll');
  } else if (morow.readProtection === 'selected') {
    unreadSubtitle = t('unreadRowSelected', { count: morow.protectedChatIds.length });
  } else if (morow.readReceiptDelaySeconds > 0) {
    unreadSubtitle = t('unreadRowDelay', { seconds: morow.readReceiptDelaySeconds });
  }

  return (
    <div className="settings-content custom-scroll morow-settings">
      <div className="morow-banner">
        <img className="morow-banner__logo" src="./morow-icons/morow.svg" alt="" draggable={false} />
        <div className="morow-banner__title">{t('settingsTitle')}</div>
        <div className="morow-banner__subtitle">{t('settingsSubtitle')}</div>
      </div>

      <IslandTitle>{t('aboutSection')}</IslandTitle>
      <Island>
        <Row
          before={<RowIcon name="info" color="blue" />}
          title={t('aboutRow')}
          dividerInset={RowDividerInset.IconCompact}
          onClick={() => openSettingsScreen({ screen: SettingsScreens.MorowAbout })}
        />
      </Island>

      <IslandTitle>{t('appearanceSection')}</IslandTitle>
      <Island>
        <Row
          before={<RowIcon name="appearance-filled" color="orange" />}
          title={t('themesRow')}
          subtitle={t('themesRowDesc')}
          after={getMorowThemeName(morow)}
          dividerInset={RowDividerInset.IconCompact}
          onClick={() => openSettingsScreen({ screen: SettingsScreens.MorowThemes })}
        />
        <Row
          before={<RowIcon name="appearance-filled" color="blue" />}
          title={t('iconsRow')}
          subtitle={t('iconsRowDesc')}
          after={getMorowIconVariant(morow.iconId).name}
          dividerInset={RowDividerInset.IconCompact}
          onClick={() => openSettingsScreen({ screen: SettingsScreens.MorowIcons })}
        />
        <Checkbox
          label={t('compactChats')}
          subLabel={t('compactChatsDesc')}
          checked={morow.compactChats}
          onCheck={(isChecked) => setMorowSettingOption({ compactChats: isChecked })}
        />
        <Checkbox
          label={t('squareAvatars')}
          subLabel={t('squareAvatarsDesc')}
          checked={morow.squareAvatars}
          onCheck={(isChecked) => setMorowSettingOption({ squareAvatars: isChecked })}
        />
        <Checkbox
          label={t('hideChatAvatars')}
          subLabel={t('hideChatAvatarsDesc')}
          checked={morow.hideChatAvatars}
          onCheck={(isChecked) => setMorowSettingOption({ hideChatAvatars: isChecked })}
        />
        <Checkbox
          label={t('hideOnline')}
          subLabel={t('hideOnlineDesc')}
          checked={morow.hideOnline}
          onCheck={(isChecked) => setMorowSettingOption({ hideOnline: isChecked })}
        />
        <Checkbox
          label={t('hideStories')}
          subLabel={t('hideStoriesDesc')}
          checked={morow.hideStories}
          onCheck={(isChecked) => setMorowSettingOption({ hideStories: isChecked })}
        />
        <Checkbox
          label={t('hideBadges')}
          subLabel={t('hideBadgesDesc')}
          checked={morow.hideBadges}
          onCheck={(isChecked) => setMorowSettingOption({ hideBadges: isChecked })}
        />
        <Checkbox
          label={t('hideFolderTabs')}
          subLabel={t('hideFolderTabsDesc')}
          checked={morow.hideFolderTabs}
          onCheck={(isChecked) => setMorowSettingOption({ hideFolderTabs: isChecked })}
        />
        <Checkbox
          label={t('monoFont')}
          subLabel={t('monoFontDesc')}
          checked={morow.monoFont}
          onCheck={(isChecked) => setMorowSettingOption({ monoFont: isChecked })}
        />
        <Checkbox
          label={t('boldMessages')}
          subLabel={t('boldMessagesDesc')}
          checked={morow.boldMessages}
          onCheck={(isChecked) => setMorowSettingOption({ boldMessages: isChecked })}
        />
        <Checkbox
          label={t('uppercaseSenderNames')}
          subLabel={t('uppercaseSenderNamesDesc')}
          checked={morow.uppercaseSenderNames}
          onCheck={(isChecked) => setMorowSettingOption({ uppercaseSenderNames: isChecked })}
        />
        <Checkbox
          label={t('underlineLinks')}
          subLabel={t('underlineLinksDesc')}
          checked={morow.underlineLinks}
          onCheck={(isChecked) => setMorowSettingOption({ underlineLinks: isChecked })}
        />
        <Checkbox
          label={t('blurMedia')}
          subLabel={t('blurMediaDesc')}
          checked={morow.blurMedia}
          onCheck={(isChecked) => setMorowSettingOption({ blurMedia: isChecked })}
        />
      </Island>

      <IslandTitle>{t('messagesSection')}</IslandTitle>
      <Island>
        <Row
          before={<RowIcon name="notifications-filled" color="red" />}
          title={t('unreadRow')}
          subtitle={unreadSubtitle}
          dividerInset={RowDividerInset.IconCompact}
          onClick={() => openSettingsScreen({ screen: SettingsScreens.MorowUnread })}
        />
        <Row
          before={<RowIcon name="folder-filled" color="green" />}
          title={t('archiveRow')}
          subtitle={t('archiveRowDesc')}
          dividerInset={RowDividerInset.IconCompact}
          onClick={() => openSettingsScreen({ screen: SettingsScreens.MorowArchive })}
        />
        <Checkbox
          label={t('keepDeleted')}
          subLabel={t('keepDeletedDesc')}
          checked={morow.keepDeleted}
          onCheck={(isChecked) => setMorowSettingOption({ keepDeleted: isChecked })}
        />
        <Checkbox
          label={t('keepEdited')}
          subLabel={t('keepEditedDesc')}
          checked={morow.keepEdited}
          onCheck={(isChecked) => setMorowSettingOption({ keepEdited: isChecked })}
        />
        <Checkbox
          label={t('hideOwnMessages')}
          subLabel={t('hideOwnMessagesDesc')}
          checked={morow.hideOwnMessages}
          onCheck={(isChecked) => setMorowSettingOption({ hideOwnMessages: isChecked })}
        />
        <Checkbox
          label={t('hideReactions')}
          subLabel={t('hideReactionsDesc')}
          checked={morow.hideReactions}
          onCheck={(isChecked) => setMorowSettingOption({ hideReactions: isChecked })}
        />
      </Island>

      <IslandTitle>{t('privacySection')}</IslandTitle>
      <Island>
        <Checkbox
          label={t('cleanLinks')}
          subLabel={t('cleanLinksDesc')}
          checked={morow.cleanLinks}
          onCheck={(isChecked) => setMorowSettingOption({ cleanLinks: isChecked })}
        />
        <Checkbox
          label={t('blockTrackers')}
          subLabel={t('blockTrackersDesc')}
          checked={morow.blockTrackers}
          onCheck={(isChecked) => setMorowSettingOption({ blockTrackers: isChecked })}
        />
        <Checkbox
          label={t('confirmExternalLinks')}
          subLabel={t('confirmExternalLinksDesc')}
          checked={morow.confirmExternalLinks}
          onCheck={(isChecked) => setMorowSettingOption({ confirmExternalLinks: isChecked })}
        />
        <Checkbox
          label={t('autoCleanPaste')}
          subLabel={t('autoCleanPasteDesc')}
          checked={morow.autoCleanPaste}
          onCheck={(isChecked) => setMorowSettingOption({ autoCleanPaste: isChecked })}
        />
      </Island>

      <IslandTitle>{t('premiumSection')}</IslandTitle>
      <Island>
        <Checkbox
          label={t('localPremium')}
          subLabel={t('localPremiumDesc')}
          checked={morow.localPremium}
          onCheck={(isChecked) => setMorowSettingOption({ localPremium: isChecked })}
        />
        <Checkbox
          label={t('hideSponsored')}
          subLabel={t('hideSponsoredDesc')}
          checked={morow.hideSponsored}
          onCheck={(isChecked) => setMorowSettingOption({ hideSponsored: isChecked })}
        />
      </Island>

      <IslandTitle>{t('toolsSection')}</IslandTitle>
      <Island>
        {TOOL_ROWS.map((row) => (
          <Row
            key={row.id}
            before={<RowIcon name={row.icon} />}
            title={t(row.titleKey)}
            dividerInset={RowDividerInset.IconCompact}
            onClick={() => setActiveTool(row.id)}
          />
        ))}
      </Island>

      <div className="morow-footer-note">{t('aboutDisclaimer')}</div>

      {activeTool && (
        <MorowToolModal
          key={activeTool}
          tool={activeTool}
          morow={morow}
          onClose={() => setActiveTool(undefined)}
        />
      )}
    </div>
  );
};

export default memo(withGlobal<OwnProps>(
  (global): Complete<StateProps> => {
    const morow = selectSharedSettings(global).morow;
    return { morow };
  },
)(MorowSettings));
