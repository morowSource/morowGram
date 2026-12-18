import { memo, useState } from '../../../../lib/teact/teact';
import { getActions, withGlobal } from '../../../../global';

import type { MorowReadProtectionMode, MorowSettings } from '../../../../morow/settings';

import { selectSharedSettings } from '../../../../global/selectors/sharedState';
import { unique } from '../../../../util/iteratees';

import useHistoryBack from '../../../../hooks/useHistoryBack';
import useMorowLang from '../../../../hooks/useMorowLang';

import Island, { IslandTitle } from '../../../gili/layout/Island';
import Button from '../../../ui/Button';
import Checkbox from '../../../ui/Checkbox';
import RadioGroup from '../../../ui/RadioGroup';

type OwnProps = {
  isActive?: boolean;
  onReset: () => void;
};

type ChatOption = {
  id: string;
  title: string;
};

type StateProps = {
  morow: MorowSettings;
  chats: ChatOption[];
};

const DELAY_OPTIONS = [0, 5, 15, 30, 60];

const MorowUnread = ({
  isActive,
  onReset,
  morow,
  chats,
}: OwnProps & StateProps) => {
  const { markChatUnread, setMorowSettingOption } = getActions();
  const t = useMorowLang();

  const [query, setQuery] = useState('');
  const [selectedChatId, setSelectedChatId] = useState('');
  const [message, setMessage] = useState('');

  useHistoryBack({
    isActive,
    onBack: onReset,
  });

  const filteredChats = chats.filter((chat) => (
    !query.trim() || chat.title.toLowerCase().includes(query.trim().toLowerCase())
  ));

  const modeDescriptionKey = morow.readProtection === 'all'
    ? 'readProtectionDescAll'
    : morow.readProtection === 'selected'
      ? 'readProtectionDescSelected'
      : 'readProtectionDescOff';

  const handleMarkUnread = () => {
    if (!selectedChatId) return;

    markChatUnread({ id: selectedChatId });
    setSelectedChatId('');
    setMessage(t('manualUnreadDone'));
  };

  const toggleProtectedChat = (chatId: string, isChecked: boolean) => {
    const nextIds = isChecked
      ? unique([...morow.protectedChatIds, chatId])
      : morow.protectedChatIds.filter((id) => id !== chatId);
    setMorowSettingOption({ protectedChatIds: nextIds });
  };

  const selectAllVisible = () => {
    const visibleIds = filteredChats.map((chat) => chat.id);
    setMorowSettingOption({ protectedChatIds: unique([...morow.protectedChatIds, ...visibleIds]) });
  };

  return (
    <div className="settings-content custom-scroll">
      <IslandTitle>{t('unreadModeTitle')}</IslandTitle>
      <Island>
        <RadioGroup
          name="morow-read-protection"
          options={[
            { label: t('readProtectionOff'), value: 'off' },
            { label: t('readProtectionAll'), value: 'all' },
            { label: t('readProtectionSelected'), value: 'selected' },
          ]}
          selected={morow.readProtection}
          onChange={(value) => setMorowSettingOption({
            readProtection: value as MorowReadProtectionMode,
          })}
        />
      </Island>
      <p className="morow-section-description">{t(modeDescriptionKey)}</p>

      {morow.readProtection === 'selected' && (
        <>
          <IslandTitle>{t('unreadProtectedListTitle')}</IslandTitle>
          <input
            className="morow-input morow-chat-list__search"
            value={query}
            onInput={(e) => setQuery(e.currentTarget.value)}
            placeholder={t('unreadSearchChats')}
          />
          <div className="morow-inline-actions">
            <Button size="tiny" color="secondary" onClick={selectAllVisible}>
              {t('unreadSelectAll')}
            </Button>
            <Button
              size="tiny"
              color="secondary"
              onClick={() => setMorowSettingOption({ protectedChatIds: [] })}
            >
              {t('unreadClearAll')}
            </Button>
          </div>
          <div className="morow-chat-list">
            {filteredChats.length ? filteredChats.map((chat) => (
              <Checkbox
                key={chat.id}
                label={chat.title}
                checked={morow.protectedChatIds.includes(chat.id)}
                onCheck={(isChecked) => toggleProtectedChat(chat.id, isChecked)}
              />
            )) : (
              <p className="morow-tool-hint">{t('unreadNoChats')}</p>
            )}
          </div>
        </>
      )}

      <IslandTitle>{t('readReceiptDelayTitle')}</IslandTitle>
      <Island>
        <RadioGroup
          name="morow-read-delay"
          options={DELAY_OPTIONS.map((seconds) => ({
            label: seconds ? t('readReceiptDelaySeconds', { seconds }) : t('readReceiptDelayOff'),
            value: String(seconds),
          }))}
          selected={String(morow.readReceiptDelaySeconds)}
          onChange={(value) => setMorowSettingOption({ readReceiptDelaySeconds: Number(value) })}
        />
      </Island>
      <p className="morow-section-description">{t('readReceiptDelayDesc')}</p>

      <IslandTitle>{t('manualUnreadTitle')}</IslandTitle>
      <Island>
        <p className="morow-section-description">{t('manualUnreadDesc')}</p>
        <div className="morow-field">
          <select
            className="morow-input"
            value={selectedChatId}
            onChange={(e) => setSelectedChatId(e.currentTarget.value)}
          >
            <option value="">{t('manualUnreadPlaceholder')}</option>
            {chats.map((chat) => (
              <option key={chat.id} value={chat.id}>{chat.title}</option>
            ))}
          </select>
        </div>
        <div className="morow-inline-actions morow-inline-actions--padded">
          <Button size="smaller" color="primary" disabled={!selectedChatId} onClick={handleMarkUnread}>
            {t('manualUnreadButton')}
          </Button>
        </div>
      </Island>
      {message && <div className="morow-tool-success">{message}</div>}
    </div>
  );
};

export default memo(withGlobal<OwnProps>(
  (global): Complete<StateProps> => {
    const chatIds = unique([
      ...(global.chats.listIds.active || []),
      ...(global.chats.listIds.archived || []),
    ]);
    const chats = chatIds
      .filter((id) => id !== global.currentUserId)
      .map((id) => {
        const chat = global.chats.byId[id];
        if (!chat) return undefined;
        const user = global.users.byId[id];
        const userName = user ? [user.firstName, user.lastName].filter(Boolean).join(' ') : '';
        return {
          id,
          title: chat.title || userName || id,
        };
      })
      .filter((option): option is ChatOption => Boolean(option))
      .slice(0, 400);

    return {
      morow: selectSharedSettings(global).morow,
      chats,
    };
  },
)(MorowUnread));