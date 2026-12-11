/**
 * The clinic's words, one entry per room in `CLINIC_ROOMS` order. Every string goes through `t()` with a literal key, so
 * the catalog extractor reads it here. The walk (`ClinicPage.tsx`) sets all of it; the frame of every subpage
 * (`Header.tsx`) reads the room's name.
 */
import { useTranslation } from 'react-i18next';

export interface Part {
  text: string;
  /** The lighter-weight phrase. */
  light?: boolean;
}

export interface RoomCopy {
  name: string;
  eyebrow: string;
  head: Part[];
  lede: string;
  links: string[];
}

export function useClinicCopy(): RoomCopy[] {
  const { t } = useTranslation('c-deeplink');
  return [
    {
      name: t('clinic.lobby-name', { defaultValue: 'Lobby' }),
      eyebrow: t('clinic.lobby-eyebrow', { defaultValue: 'RMH Deeplink / Night City' }),
      head: [
        { text: t('clinic.lobby-h1', { defaultValue: 'Cyberware for sight,' }) },
        { text: t('clinic.lobby-h2', { defaultValue: 'thought and strength.' }), light: true },
      ],
      lede: t('clinic.lobby-lede', {
        defaultValue:
          'RMH Deeplink designs and builds neural links, optical implants and replacement limbs in Night City. Each one is developed, machined and tested by our own engineers.',
      }),
      links: [
        t('clinic.link-overview', { defaultValue: 'Overview' }),
        t('clinic.link-charter', { defaultValue: 'Charter' }),
      ],
    },
    {
      name: t('clinic.research-name', { defaultValue: 'Research wing' }),
      eyebrow: t('clinic.research-eyebrow', { defaultValue: 'Room 02 / Research / the Co-scientist' }),
      head: [
        { text: t('clinic.research-h1', { defaultValue: 'The Co-scientist,' }) },
        { text: t('clinic.research-h2', { defaultValue: 'a research lab on a chip.' }), light: true },
      ],
      lede: t('clinic.research-lede', {
        defaultValue:
          'The DL-CS1 is a cyberdeck chip that slots into a neural port. It takes a research question through hypothesis, protocol, simulation, analysis and report, and it shows its error bars.',
      }),
      links: [
        t('clinic.link-co-scientist', { defaultValue: 'The co-scientist' }),
        t('clinic.link-methods', { defaultValue: 'Methods' }),
        t('clinic.link-open-problems', { defaultValue: 'Open problems' }),
        t('clinic.link-bibliography', { defaultValue: 'Bibliography' }),
      ],
    },
    {
      name: t('clinic.scan-name', { defaultValue: 'Scan room' }),
      eyebrow: t('clinic.scan-eyebrow', { defaultValue: 'Room 03 / Scan' }),
      head: [
        { text: t('clinic.scan-h1', { defaultValue: 'Diagnostics that map' }) },
        { text: t('clinic.scan-h2', { defaultValue: 'your nervous system.' }), light: true },
      ],
      lede: t('clinic.scan-lede', {
        defaultValue:
          'The Deeplink scanner images every implant in the body and measures the neural load each one adds. It reads hardware from any maker and shows how much capacity you have left.',
      }),
      links: [t('clinic.link-instrument', { defaultValue: 'Instrument' })],
    },
    {
      name: t('clinic.optics-name', { defaultValue: 'Optics lab' }),
      eyebrow: t('clinic.optics-eyebrow', { defaultValue: 'Room 04 / Optics / lenses by Kiroshi Opticals' }),
      head: [
        { text: t('clinic.optics-h1', { defaultValue: 'Optics that see' }) },
        { text: t('clinic.optics-h2', { defaultValue: 'past human range.' }), light: true },
      ],
      lede: t('clinic.optics-lede', {
        defaultValue:
          'The Deeplink optic is a full retinal implant with Kiroshi lenses. It gives twenty times zoom, low-light and thermal vision, and a display that labels what you are looking at.',
      }),
      links: [
        t('clinic.link-signal-quality', { defaultValue: 'Signal quality' }),
        t('clinic.link-decoder-design', { defaultValue: 'Decoder design' }),
      ],
    },
    {
      name: t('clinic.neural-name', { defaultValue: 'Neural lab' }),
      eyebrow: t('clinic.neural-eyebrow', { defaultValue: 'Room 05 / Neural / hardware by Zetatech' }),
      head: [
        { text: t('clinic.neural-h1', { defaultValue: 'Neural links' }) },
        { text: t('clinic.neural-h2', { defaultValue: 'that read intent directly.' }), light: true },
      ],
      lede: t('clinic.neural-lede', {
        defaultValue:
          'A cortical array reads motor intent and drives limbs, vehicles and software without a keyboard or a wheel. Paired with a Zetatech Sandevistan, it cuts reaction time to a few milliseconds.',
      }),
      links: [
        t('clinic.link-atlas', { defaultValue: 'Atlas' }),
        t('clinic.link-calibration-drift', { defaultValue: 'Calibration drift' }),
      ],
    },
    {
      name: t('clinic.foundry-name', { defaultValue: 'Foundry' }),
      eyebrow: t('clinic.foundry-eyebrow', { defaultValue: 'Room 06 / Foundry / steel from the Arasaka Corporation' }),
      head: [
        { text: t('clinic.foundry-h1', { defaultValue: 'Limbs and blades' }) },
        { text: t('clinic.foundry-h2', { defaultValue: 'machined in house.' }), light: true },
      ],
      lede: t('clinic.foundry-lede', {
        defaultValue:
          'We build full arm and leg replacements, reinforced joints and forearm blades on titanium frames. A Deeplink arm lifts four hundred kilograms and can still thread a needle.',
      }),
      links: [
        t('clinic.link-capabilities', { defaultValue: 'Capabilities' }),
        t('clinic.link-closed-loop', { defaultValue: 'Closed-loop simulation' }),
        t('clinic.link-dataset-audit', { defaultValue: 'Dataset audit' }),
      ],
    },
    {
      name: t('clinic.theatre-name', { defaultValue: 'Theatre' }),
      eyebrow: t('clinic.theatre-eyebrow', { defaultValue: 'Room 07 / Theatre / cover by Trauma Team International' }),
      head: [
        { text: t('clinic.theatre-h1', { defaultValue: 'Built-in monitoring' }) },
        { text: t('clinic.theatre-h2', { defaultValue: 'with Trauma Team response.' }), light: true },
      ],
      lede: t('clinic.theatre-lede', {
        defaultValue:
          'Every Deeplink system carries a biomonitor that tracks vital signs and implant health. If either fails, it sends your location to Trauma Team International.',
      }),
      links: [t('clinic.link-ethics', { defaultValue: 'Ethics' })],
    },
    {
      name: t('clinic.recovery-name', { defaultValue: 'Recovery' }),
      eyebrow: t('clinic.recovery-eyebrow', { defaultValue: 'Room 08 / Recovery' }),
      head: [
        { text: t('clinic.recovery-h1', { defaultValue: 'Firmware that keeps' }) },
        { text: t('clinic.recovery-h2', { defaultValue: 'every implant tuned.' }), light: true },
      ],
      lede: t('clinic.recovery-lede', {
        defaultValue:
          'Deeplink firmware recalibrates each implant as your body changes and reports its own accuracy. Updates load through a wired port only, so nothing reaches it over the air.',
      }),
      links: [
        t('clinic.link-write-up', { defaultValue: 'Write-up' }),
        t('clinic.link-glossary', { defaultValue: 'Glossary' }),
      ],
    },
  ];
}
