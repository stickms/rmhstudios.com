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
        { text: t('clinic.lobby-h1', { defaultValue: 'Cyberware, designed and built' }) },
        { text: t('clinic.lobby-h2', { defaultValue: 'in one building.' }), light: true },
      ],
      lede: t('clinic.lobby-lede', {
        defaultValue:
          'RMH Deeplink designs, machines and fits neural links, optics and limbs here. Every part ships with its measured failure rate.',
      }),
      links: [t('clinic.link-overview', { defaultValue: 'Overview' }), t('clinic.link-charter', { defaultValue: 'Charter' })],
    },
    {
      name: t('clinic.research-name', { defaultValue: 'Research wing' }),
      eyebrow: t('clinic.research-eyebrow', { defaultValue: 'Room 02 / Research' }),
      head: [
        { text: t('clinic.research-h1', { defaultValue: 'Four studies' }) },
        { text: t('clinic.research-h2', { defaultValue: 'are running now.' }), light: true },
      ],
      lede: t('clinic.research-lede', {
        defaultValue:
          'Decoder drift, closed-loop simulation, signal quality and implant rejection. Each study runs on simulated data with a known answer before it reaches a patient.',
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
        { text: t('clinic.scan-h1', { defaultValue: 'The implant load scan' }) },
        { text: t('clinic.scan-h2', { defaultValue: 'comes first.' }), light: true },
      ],
      lede: t('clinic.scan-lede', {
        defaultValue:
          'The scan counts the hardware you already carry and how your nervous system is coping with it. The result decides what we will fit.',
      }),
      links: [t('clinic.link-instrument', { defaultValue: 'Instrument' })],
    },
    {
      name: t('clinic.optics-name', { defaultValue: 'Optics lab' }),
      eyebrow: t('clinic.optics-eyebrow', { defaultValue: 'Room 04 / Optics / lenses by Kiroshi Opticals' }),
      head: [
        { text: t('clinic.optics-h1', { defaultValue: 'The Deeplink optic' }) },
        { text: t('clinic.optics-h2', { defaultValue: 'shows its confidence.' }), light: true },
      ],
      lede: t('clinic.optics-lede', {
        defaultValue:
          'A retinal implant with Kiroshi lenses. Each overlay carries a confidence value, so you can tell a measurement from an estimate.',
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
        { text: t('clinic.neural-h1', { defaultValue: 'The neural link' }) },
        { text: t('clinic.neural-h2', { defaultValue: 'logs its own drift.' }), light: true },
      ],
      lede: t('clinic.neural-lede', {
        defaultValue:
          'A cortical array paired with a Zetatech Sandevistan. Decoders lose accuracy over months, so the link records the loss and books its own retune.',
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
        { text: t('clinic.foundry-h1', { defaultValue: 'Every part is machined' }) },
        { text: t('clinic.foundry-h2', { defaultValue: 'and tested here.' }), light: true },
      ],
      lede: t('clinic.foundry-lede', {
        defaultValue:
          'Housings, electrodes and blades are made on site. Each batch is tested to failure and the results are published with the part.',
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
        { text: t('clinic.theatre-h1', { defaultValue: 'One surgeon' }) },
        { text: t('clinic.theatre-h2', { defaultValue: 'signs every chart.' }), light: true },
      ],
      lede: t('clinic.theatre-lede', {
        defaultValue:
          'A named surgeon carries out the install and answers for it. Trauma Team cover begins at the first incision.',
      }),
      links: [t('clinic.link-ethics', { defaultValue: 'Ethics' })],
    },
    {
      name: t('clinic.recovery-name', { defaultValue: 'Recovery' }),
      eyebrow: t('clinic.recovery-eyebrow', { defaultValue: 'Room 08 / Recovery' }),
      head: [
        { text: t('clinic.recovery-h1', { defaultValue: 'Calibration' }) },
        { text: t('clinic.recovery-h2', { defaultValue: 'at thirty days.' }), light: true },
      ],
      lede: t('clinic.recovery-lede', {
        defaultValue:
          'You stay one night. You return after thirty days for calibration, which is included in the price.',
      }),
      links: [
        t('clinic.link-write-up', { defaultValue: 'Write-up' }),
        t('clinic.link-glossary', { defaultValue: 'Glossary' }),
      ],
    },
  ];
}
