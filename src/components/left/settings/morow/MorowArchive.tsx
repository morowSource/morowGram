import {
  memo, useEffect, useState,
} from '../../../../lib/teact/teact';

import type { MorowArchiveRecord } from '../../../../morow/archive';

import { clearArchiveRecords, loadArchiveRecords } from '../../../../morow/archive';

import useHistoryBack from '../../../../hooks/useHistoryBack';
import useMorowLang from '../../../../hooks/useMorowLang';

import Button from '../../../ui/Button';

type OwnProps = {
  isActive?: boolean;
  onReset: () => void;
};

const MorowArchive = ({
  isActive,
  onReset,
}: OwnProps) => {
  const t = useMorowLang();

  const [records, setRecords] = useState<MorowArchiveRecord[]>([]);
  const [query, setQuery] = useState('');
  const [isLoading, setIsLoading] = useState(false);
  const [isConfirmClear, setIsConfirmClear] = useState(false);
  const [message, setMessage] = useState('');

  useHistoryBack({
    isActive,
    onBack: onReset,
  });

  async function refresh() {
    setIsLoading(true);
    try {
      const storedRecords = await loadArchiveRecords();
      setRecords(storedRecords);
    } catch {
      setMessage(t('error'));
    } finally {
      setIsLoading(false);
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  const filteredRecords = records.filter((record) => {
    const search = query.trim().toLowerCase();
    if (!search) return true;
    return record.chatId.toLowerCase().includes(search)
      || (record.senderId || '').toLowerCase().includes(search)
      || (record.text || '').toLowerCase().includes(search)
      || (record.newText || '').toLowerCase().includes(search);
  });

  const handleClear = async () => {
    await clearArchiveRecords();
    setRecords([]);
    setIsConfirmClear(false);
    setMessage('');
  };

  const handleExport = () => {
    if (!records.length) return;

    const blob = new Blob([JSON.stringify(records, undefined, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = 'morowgram-archive.json';
    link.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="settings-content custom-scroll">
      <p className="morow-section-description">{t('archiveRowDesc')}</p>
      <p className="morow-tool-hint">{t('archiveCount', { count: records.length })}</p>

      <input
        className="morow-input morow-chat-list__search"
        value={query}
        onInput={(e) => setQuery(e.currentTarget.value)}
        placeholder={t('archiveSearchPlaceholder')}
      />

      <div className="morow-inline-actions morow-inline-actions--padded">
        <Button size="tiny" color="secondary" disabled={isLoading} onClick={() => void refresh()}>
          {t('archiveRefresh')}
        </Button>
        <Button size="tiny" color="secondary" disabled={!records.length} onClick={handleExport}>
          {t('archiveExport')}
        </Button>
        {!isConfirmClear ? (
          <Button size="tiny" color="danger" disabled={!records.length} onClick={() => setIsConfirmClear(true)}>
            {t('archiveClear')}
          </Button>
        ) : (
          <>
            <Button size="tiny" color="secondary" onClick={() => setIsConfirmClear(false)}>
              {t('archiveCancel')}
            </Button>
            <Button size="tiny" color="danger" onClick={() => void handleClear()}>
              {t('archiveConfirm')}
            </Button>
          </>
        )}
      </div>

      {isConfirmClear && <p className="morow-tool-hint">{t('archiveClearConfirm')}</p>}

      {!filteredRecords.length ? (
        <p className="morow-tool-hint">{t('archiveEmpty')}</p>
      ) : filteredRecords.map((record) => (
        <div key={record.id} className="morow-archive-item">
          <div className="morow-archive-item__header">
            <span className={`morow-chip${record.kind === 'deleted' ? ' morow-chip--danger' : ''}`}>
              {record.kind === 'deleted' ? t('archiveDeleted') : t('archiveEdited')}
            </span>
            <span>{new Date(record.recordedAt).toLocaleString()}</span>
          </div>

          {record.kind === 'edited' ? (
            <>
              <div className="morow-tool-hint">{t('archiveFrom')}</div>
              <div className="morow-archive-item__quote">{record.text || t('archiveNoText')}</div>
              <div className="morow-tool-hint">{t('archiveTo')}</div>
              <div className="morow-archive-item__quote">{record.newText || t('archiveNoText')}</div>
            </>
          ) : (
            <div className="morow-archive-item__text">{record.text || t('archiveNoText')}</div>
          )}

          {Boolean(record.mediaTypes?.length) && (
            <div className="morow-archive-item__meta">
              {t('archiveMedia', { types: record.mediaTypes!.join(', ') })}
            </div>
          )}
          <div className="morow-archive-item__meta">
            {t('archiveChat', { chatId: record.chatId })} · {t('archiveSender', { senderId: record.senderId || '—' })}
          </div>
          <div className="morow-archive-item__meta">
            {t('archiveRecorded', { date: new Date(record.recordedAt).toLocaleString() })}
          </div>
        </div>
      ))}

      {message && <div className="morow-tool-error">{message}</div>}
    </div>
  );
};

export default memo(MorowArchive);