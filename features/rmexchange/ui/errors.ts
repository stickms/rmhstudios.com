/** One sentence per exchange error code (spec "Errors"). */
import type { TFunction } from 'i18next';
import type { ExchangeErrorCode } from '@features/rmexchange/engine/types';

export function errorMessage(t: TFunction, code: ExchangeErrorCode): string {
  switch (code) {
    case 'insufficient_funds':
      return t('error.insufficientFunds', { defaultValue: 'Not enough cash for this order.' });
    case 'insufficient_position':
      return t('error.insufficientPosition', { defaultValue: 'You can only sell what you hold.' });
    case 'market_closed':
      return t('error.marketClosed', { defaultValue: 'The market is closed. Place a limit order to rest until the open.' });
    case 'post_only_would_cross':
      return t('error.postOnly', { defaultValue: 'Post-only would cross the book, so it was rejected.' });
    case 'unknown_symbol':
      return t('error.unknownSymbol', { defaultValue: 'Unknown symbol.' });
    case 'invalid_qty':
      return t('error.invalidQty', { defaultValue: 'That quantity is not valid for this instrument.' });
    case 'invalid_price':
      return t('error.invalidPrice', { defaultValue: 'That price is not on the tick.' });
    case 'not_found':
      return t('error.notFound', { defaultValue: 'That order is no longer open.' });
    case 'rate_limited':
      return t('error.rateLimited', { defaultValue: 'Too many requests. Wait a moment.' });
    default:
      return t('error.unavailable', { defaultValue: 'The exchange is unavailable. Try again shortly.' });
  }
}
