import type { GlobalState } from '../global/types';

import { selectSharedSettings } from '../global/selectors/sharedState';

export function isMorowReadProtected(global: GlobalState, chatId: string) {
  const { morow } = selectSharedSettings(global);
  if (morow.readProtection === 'all') return true;
  if (morow.readProtection === 'selected') return morow.protectedChatIds.includes(chatId);
  return false;
}

export function getMorowReadReceiptDelayMs(global: GlobalState) {
  return Math.max(0, selectSharedSettings(global).morow.readReceiptDelaySeconds) * 1000;
}
