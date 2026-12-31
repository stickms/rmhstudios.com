/** The queues of `web-rs/crates/jobs/src/delivery.rs`, in its order. */
export const NAMES: readonly string[] = [
  'outbox.drain',
  'notify.quiet-hours-flush',
  'webhooks.retry',
  'sohumtracker.voice-alert',
  'streak.reminder-sweep',
  'lights-out.recap',
];
