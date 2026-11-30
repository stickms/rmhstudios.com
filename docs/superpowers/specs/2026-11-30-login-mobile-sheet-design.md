# Login on phones: full-background painting and a bottom sheet

Status: awaiting approval. Size: small change.

## Intent

On a phone, `/login` shows the painting as a short band and squeezes the form into the space beneath it. The owner
dislikes how that looks. They want the painting to fill the whole background and the sign-in to float on top as a modal.
They first asked for the background to be blurred, then dropped that: the sheet covering part of the painting already
solves what the blur was for, so the painting stays sharp.

## Goals

- Below the `lg` breakpoint the painting fills the whole page behind the sign-in.
- The sign-in is a bottom sheet anchored to the bottom of the page, with the painting visible above it.
- Every existing state works unchanged inside the sheet: sign in, sign up (with avatar), email code, two-step code,
  two-step offer and setup, forgot password, link notices.

## Non-goals

- The desktop layout (50/50 split from `lg` up) does not change.
- No change to auth logic, copy, providers or the random pick of painting.
- No blur on the finished background. The only softness is the existing loading step: the 48px preview, then the
  soft 320px image, each fading into the next until the sharp painting is there (the blur is baked into those small
  images, no CSS filter).

## Anti-goals

- No `position: fixed` layer flush to a screen edge or covering the viewport (iOS edge contract). The painting is
  `absolute` inside the page, and the page scrolls as a document.
- No gradients and no CSS `filter` (Steel flat rules). Any darkening is one flat tint.

## Constraints

- Site tier: tokens and `ui/` primitives only, `.surface-overlay` for the sheet, 1px border, shadow only on the overlay.
- New wording through `t()` with `pnpm i18n:extract`. Check Day and Night at 390px and 1280px, plus Arabic.
- `LoginPainting` stays a lazily loaded module.

## Approaches

1. **Centered card (A).** Closest to a literal modal, least new layout. The painting is mostly covered.
2. **Bottom sheet (B), chosen by the owner.** Shows the most painting, controls in thumb reach, grows upward when the
   email form or sign-up opens.
3. **Blurred background.** Dropped by the owner: the sheet makes it unnecessary, and it would have needed an exception
   to Steel B2.

Mockups (these show a softened background, which is no longer wanted): https://claude.ai/artifact/LDzsgCXB1UaRqZBrmrBC8E

## Design

- `app/routes/login.tsx`: below `lg`, `<main>` becomes `relative flex min-h-dvh flex-col justify-end`. The painting wrapper
  becomes `absolute inset-0` (the bottom border and fixed band height go) and the form column becomes the sheet: full
  width, top corners rounded with the site radius token, `.surface-overlay`, a small grab bar, safe-area bottom padding.
  From `lg` up the existing grid is kept as is.
- Sheet header: left-aligned "Welcome back" and subheading. The logo and "RMH Studios" kicker sit on the painting above
  the sheet.
- `components/auth/LoginPainting.tsx`: no change in how it loads. The preview, 320px and 800px steps already fill their
  parent and develop in three steps (blurry while loading, sharp once loaded), so they now simply fill the page. Only the focal point (`object-position`) may need
  a tweak for a tall phone screen.
- Night: one flat tint over the painting so the logo and kicker stay readable.

## My calls (change any of these)

- **Back to home** becomes a small overlay pill at the top left of the painting, offset by the safe-area inset, instead
  of a link at the bottom of the sheet. The mockup left it out, so this is new.
- The logo and kicker on the painting need readable contrast over every painting in both modes. If a flat tint cannot
  give that, they move into the sheet header.
- The breakpoint stays `lg` (1024px), so tablets get the same sheet over a full painting.
- On a phone the 800px image is stretched to a tall screen. If it looks soft, load the 1600px one from a lower width.
