/** One sentence per exchange error code (spec "Errors"). */
import type { TFunction } from 'i18next';
import type { ExchangeErrorCode } from '@features/rmexchange/engine/types';

export function errorMessage(t: TFunction, code: ExchangeErrorCode): string {
  switch (code) {
    case 'insufficient_funds':
      return t('error.insufficientFunds', { ns: 'rmexchange', defaultValue: 'Not enough cash for this order.' });
    case 'insufficient_position':
      return t('error.insufficientPosition', { ns: 'rmexchange', defaultValue: 'Not enough of this holding free to sell.' });
    case 'insufficient_margin':
      return t('error.insufficientMargin', {
        ns: 'rmexchange',
        defaultValue: 'Not enough free cash for the short: it needs 50% of its value on top of the proceeds.',
      });
    case 'market_closed':
      return t('error.marketClosed', { ns: 'rmexchange', defaultValue: 'The market is closed. Place a limit order to rest until the open.' });
    case 'post_only_would_cross':
      return t('error.postOnly', { ns: 'rmexchange', defaultValue: 'Post-only would cross the book, so it was rejected.' });
    case 'unknown_symbol':
      return t('error.unknownSymbol', { ns: 'rmexchange', defaultValue: 'Unknown symbol.' });
    case 'invalid_qty':
      return t('error.invalidQty', { ns: 'rmexchange', defaultValue: 'That quantity is not valid for this instrument.' });
    case 'invalid_price':
      return t('error.invalidPrice', { ns: 'rmexchange', defaultValue: 'That price is not on the tick.' });
    case 'not_found':
      return t('error.notFound', { ns: 'rmexchange', defaultValue: 'That order is no longer open.' });
    case 'rate_limited':
      return t('error.rateLimited', { ns: 'rmexchange', defaultValue: 'Too many requests. Wait a moment.' });
    default:
      return t('error.unavailable', { ns: 'rmexchange', defaultValue: 'The exchange is unavailable. Try again shortly.' });
  }
}
