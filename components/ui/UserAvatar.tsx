import { useState } from 'react';
import { OptimizedImage } from './OptimizedImage';

interface UserAvatarProps {
  src: string | null | undefined;
  alt: string;
  /** Display size in pixels (default 32) */
  size?: number;
  className?: string;
  fallbackName?: string;
  /** With no picture: the default avatar (the default), or the name's initials on a pool (`.lq-initials`, liquid.css),
   *  for a list of people where one repeated stamp would read as a template. */
  fallback?: 'image' | 'initials';
}

/** "Marta Ruiz" -> "MR", "dele" -> "D": the first letter of the first two words, by grapheme, upper-cased. */
export function initialsOf(name: string): string {
  const words = name.trim().replace(/^@/, '').split(/\s+/).filter(Boolean).slice(0, 2);
  return words.map((w) => Array.from(w)[0] ?? '').join('').toLocaleUpperCase();
}

const DEFAULT_AVATAR = '/images/social/default_avatar.png';

/**
 * Optimized user avatar component.
 * Proxies external avatar URLs through the image optimizer for WebP conversion
 * and proper sizing. Falls back to initials or default avatar.
 *
 * Steel K11: a circle. No ring, no glow, no status dot. When the avatar is a control, the button or link around
 * it is the control.
 */
export function UserAvatar({ src, alt, size = 32, className = '', fallbackName, fallback = 'image' }: UserAvatarProps) {
  // When the (possibly proxied) avatar fails to load — e.g. a 502 from the
  // image proxy or a dead remote avatar — fall back to the default avatar.
  const [imgError, setImgError] = useState(false);

  // The two `<img>` branches carry the same `object-cover` + inline box as the
  // proxied one below. `width`/`height` attributes alone do not survive the
  // `img { height: auto }` in the base reset, so a non-square source rendered at
  // its own aspect ratio — a 40px circle came out a 40×21 lozenge — and an
  // avatar is a circle at every call site.
  if ((!src || imgError) && fallback === 'initials' && fallbackName && initialsOf(fallbackName)) {
    return (
      <span
        data-slot="avatar"
        role={alt ? 'img' : undefined}
        aria-label={alt || undefined}
        aria-hidden={alt ? undefined : true}
        className={`lq-initials ${className}`}
        style={{
          width: size,
          height: size,
          fontSize: Math.round(size * 0.38),
        }}
      >
        {initialsOf(fallbackName)}
      </span>
    );
  }

  if (!src || imgError) {
    return (
      <img
        src={DEFAULT_AVATAR}
        alt={alt}
        width={size}
        height={size}
        data-slot="avatar"
        suppressHydrationWarning
        className={`rounded-full shrink-0 object-cover ${className}`}
        style={{
          width: size,
          height: size,
        }}
      />
    );
  }

  // Local images (default avatar) don't need proxy
  if (src.startsWith('/')) {
    return (
      <img
        src={src}
        alt={alt}
        width={size}
        height={size}
        data-slot="avatar"
        suppressHydrationWarning
        className={`rounded-full shrink-0 object-cover ${className}`}
        style={{
          width: size,
          height: size,
        }}
        onError={() => setImgError(true)}
      />
    );
  }

  return (
    <OptimizedImage
      src={src}
      alt={alt}
      width={size * 2}
      height={size * 2}
      // The real slot, not the 2x `width`: the browser picks the srcset file from it. At 2x `width` a 48px avatar on a
      // 2x screen asked for the 320 file while every 28px one asked for the 160, so the same face was two downloads
      // and the post page's avatars popped in late. Every avatar up to ~53px now resolves to the one 160 file.
      sizes={`${size}px`}
      quality={75}
      // An avatar is tiny and is on screen the moment its row is: no lazy gate, no async decode, so a cached one is in
      // the first frame instead of flashing in a frame later.
      loading="eager"
      decoding="sync"
      // React's server renderer writes a `<link rel="preload" as="image">` into the head for every eager image, the
      // first ten ahead of the stylesheets, so a feed's avatars queued in front of the render-blocking CSS. It skips
      // an image marked low priority, and a 28px avatar is exactly that: it should not compete with the sheet or text.
      fetchPriority="low"
      data-slot="avatar"
      className={`rounded-full shrink-0 object-cover bg-site-bg-subtle ${className}`}
      style={{
        width: size,
        height: size,
      }}
      onError={() => setImgError(true)}
    />
  );
}
