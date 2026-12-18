import type { ApiMessage, MediaContent } from '../api/types';

import { getMessageText } from '../global/helpers/messages';
import { MOROW_ARCHIVE_IDB_STORE } from '../util/browser/idb';

export type MorowArchiveRecordKind = 'deleted' | 'edited';

export type MorowArchiveRecord = {
  id: string;
  kind: MorowArchiveRecordKind;
  chatId: string;
  messageId: number;
  senderId?: string;
  messageDate: number;
  recordedAt: number;
  text?: string;
  newText?: string;
  mediaTypes?: string[];
};

const ARCHIVE_RECORDS_KEY = 'records';
const MAX_ARCHIVE_RECORDS = 5000;
const MEDIA_KEYS: (keyof MediaContent)[] = [
  'photo',
  'video',
  'document',
  'sticker',
  'audio',
  'voice',
  'pollId',
  'webPage',
  'location',
  'contact',
  'invoice',
  'game',
  'storyData',
  'giveaway',
  'giveawayResults',
  'dice',
  'paidMedia',
  'todo',
  'widget',
];

let writeQueue: Promise<void> = Promise.resolve();

export function buildArchiveId(chatId: string, messageId: number) {
  return `${chatId}:${messageId}:${Date.now()}:${Math.random().toString(36).slice(2, 10)}`;
}

function getMessageTextValue(message: Partial<ApiMessage>) {
  return getMessageText(message as ApiMessage)?.text || undefined;
}

function getMediaTypes(message: Partial<ApiMessage>) {
  const content = message.content;
  if (!content) return undefined;

  const types = MEDIA_KEYS.filter((key) => Boolean(content[key]));
  return types.length ? types : undefined;
}

export function buildDeletedArchiveRecord(chatId: string, message: ApiMessage): MorowArchiveRecord {
  return {
    id: buildArchiveId(chatId, message.id),
    kind: 'deleted',
    chatId,
    messageId: message.id,
    senderId: message.senderId,
    messageDate: message.date,
    recordedAt: Date.now(),
    text: getMessageTextValue(message),
    mediaTypes: getMediaTypes(message),
  };
}

export function buildEditedArchiveRecord(
  chatId: string,
  oldMessage: ApiMessage,
  newMessage: Partial<ApiMessage>,
): MorowArchiveRecord {
  return {
    id: buildArchiveId(chatId, oldMessage.id),
    kind: 'edited',
    chatId,
    messageId: oldMessage.id,
    senderId: oldMessage.senderId,
    messageDate: oldMessage.date,
    recordedAt: Date.now(),
    text: getMessageTextValue(oldMessage),
    newText: getMessageTextValue(newMessage),
    mediaTypes: getMediaTypes(oldMessage),
  };
}

export async function loadArchiveRecords(): Promise<MorowArchiveRecord[]> {
  const records = await MOROW_ARCHIVE_IDB_STORE.get<MorowArchiveRecord[]>(ARCHIVE_RECORDS_KEY);
  return Array.isArray(records) ? records : [];
}

export function appendArchiveRecords(records: MorowArchiveRecord[]) {
  if (!records.length) return Promise.resolve();

  writeQueue = writeQueue
    .then(async () => {
      const current = await loadArchiveRecords();
      const next = [...records, ...current].slice(0, MAX_ARCHIVE_RECORDS);
      await MOROW_ARCHIVE_IDB_STORE.set(ARCHIVE_RECORDS_KEY, next);
    })
    .catch((err) => {
      // eslint-disable-next-line no-console
      console.warn('Failed to save morowGram archive records:', err);
    });

  return writeQueue;
}

export async function clearArchiveRecords() {
  await MOROW_ARCHIVE_IDB_STORE.del(ARCHIVE_RECORDS_KEY);
}