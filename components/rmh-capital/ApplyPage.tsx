/**
 * RMH Capital, an application page (`/careers/apply/students` and `/careers/apply/experienced`), one per door on
 * Careers. A tape of two screens: the lead (the door's name as the page title, one sentence and the facts of the
 * program) and the application form. The form is built from the same parts as Contact's: the `rc-field` kit, a message
 * for each empty or malformed field in plain words, focus on the first of them, and a thanks line that takes focus.
 * It sends nothing and keeps nothing: a good submission clears the form and shows the thanks. `?program=` on the
 * students page preselects the program.
 *
 * design.md: section 1 (every screen whole, nothing under the bar), section 3 (page title rc-t-display, the form's
 * opener rc-t-section in Ink), section 6 (no invented date, number of places or deadline).
 */
import { useEffect, useRef, useState } from 'react';
import type { ChangeEvent, FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { BUSINESS_IDS } from '@/lib/rmh-capital/ids';
import type { ApplyTrack } from '@/lib/rmh-capital/ids';
import { useAxes } from './chrome/axes';
import { businessName } from './content/businesses';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { useOffices } from './ui/offices';

/** The programs a student or graduate applies to: the two on Careers that take students. */
export const STUDENT_PROGRAMS = ['campus', 'engineering'] as const;
export type StudentProgram = (typeof STUDENT_PROGRAMS)[number];
const isProgram = (v: string | undefined): v is StudentProgram =>
  v !== undefined && (STUDENT_PROGRAMS as readonly string[]).includes(v);

type FieldName = 'name' | 'email' | 'business' | 'school' | 'employer' | 'role' | 'why';
type FieldErrors = Partial<Record<FieldName, 'missing' | 'invalid'>>;

/** The fields each door requires, in the order the form lists them (the first that fails takes focus). */
const REQUIRED: Record<ApplyTrack, readonly FieldName[]> = {
  students: ['name', 'email', 'business', 'school', 'why'],
  experienced: ['name', 'email', 'business', 'employer', 'role', 'why'],
};

/**
 * What is wrong with an application: each required field that is empty, and an email that is not an address. `value`
 * reads a field by name; `emailMalformed` is the browser's own verdict on the email field.
 */
export function checkApplication(
  track: ApplyTrack,
  value: (n: FieldName) => string,
  emailMalformed: boolean,
): FieldErrors {
  const next: FieldErrors = {};
  for (const n of REQUIRED[track]) {
    if (!value(n).trim()) next[n] = 'missing';
  }
  if (!next.email && emailMalformed) next.email = 'invalid';
  return next;
}

export default function ApplyPage({ track, initialProgram }: { track: ApplyTrack; initialProgram?: string }) {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const offices = useOffices();
  const students = track === 'students';
  const [program, setProgram] = useState<StudentProgram>(isProgram(initialProgram) ? initialProgram : 'campus');
  const [sent, setSent] = useState(false);
  const [errors, setErrors] = useState<FieldErrors>({});
  const successRef = useRef<HTMLParagraphElement>(null);
  const formRef = useRef<HTMLFormElement>(null);

  /** Brings the form's panel to the start of the screen, which is its stop, unless part of it is already on screen. */
  const showForm = () => {
    const panel = formRef.current?.closest<HTMLElement>('[data-rc-panel]');
    if (!panel) return;
    const r = panel.getBoundingClientRect();
    // Any part of it on screen is the stop it is on (a phone's form is two screens wide): leave it there.
    if (r.left < window.innerWidth - 1 && r.right > 1) return;
    panel.scrollIntoView({ block: 'nearest', inline: 'start' });
  };

  // A link that names a program comes for the form: open the tape at its stop once the tape has measured its panels.
  // A reader who came back to the page and was put where they left it is left there.
  useEffect(() => {
    if (!isProgram(initialProgram)) return;
    setProgram(initialProgram);
    if (!students) return;
    const id = window.setTimeout(() => {
      const scroller = formRef.current?.closest<HTMLElement>('[data-rc-scroller]');
      if (scroller && Math.abs(scroller.scrollLeft) > 8) return;
      showForm();
    }, 350);
    return () => window.clearTimeout(id);
  }, [initialProgram, students]);

  // Once the thanks is on the page, focus it and bring it to the screen.
  useEffect(() => {
    if (!sent) return;
    const el = successRef.current;
    if (!el) return;
    el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    showForm();
    el.focus({ preventScroll: true });
  }, [sent]);

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = e.currentTarget;
    const field = (n: FieldName) =>
      form.elements.namedItem(n) as HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;
    const next = checkApplication(track, (n) => field(n).value, (field('email') as HTMLInputElement).validity.typeMismatch);
    setErrors(next);
    const firstBad = REQUIRED[track].find((n) => next[n]);
    if (firstBad) {
      setSent(false);
      showForm();
      const el = field(firstBad);
      el.focus({ preventScroll: true });
      el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      return;
    }
    // Nothing is sent or stored: the form clears and the thanks takes its place.
    form.reset();
    setProgram(isProgram(initialProgram) ? initialProgram : 'campus');
    setSent(true);
  };
  /** A field's message goes as soon as its value is valid: filled, and for the email a real address. */
  const clearError = (n: FieldName, el: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement) => {
    const valid = el.value.trim() !== '' && (n !== 'email' || !(el as HTMLInputElement).validity.typeMismatch);
    if (valid) setErrors((cur) => (cur[n] ? { ...cur, [n]: undefined } : cur));
  };
  const errorText = (n: FieldName): string | null => {
    const e = errors[n];
    if (!e) return null;
    switch (n) {
      case 'name':
        return t('ax-contact-err-name', { defaultValue: 'Enter your full name.' });
      case 'email':
        return e === 'invalid'
          ? t('ax-contact-err-email-invalid', { defaultValue: 'Enter an email address like name@example.com.' })
          : t('ax-contact-err-email', { defaultValue: 'Enter your email address.' });
      case 'business':
        return t('ax-apply-err-business', { defaultValue: 'Choose a business.' });
      case 'school':
        return t('ax-apply-err-school', { defaultValue: 'Enter your school.' });
      case 'employer':
        return t('ax-apply-err-employer', { defaultValue: 'Enter your current employer.' });
      case 'role':
        return t('ax-apply-err-role', { defaultValue: 'Enter the role you are seeking.' });
      case 'why':
        return t('ax-apply-err-why', { defaultValue: 'Tell us why this business.' });
    }
  };
  /** The attributes that tie a field to its message. */
  const fieldProps = (n: FieldName) => ({
    'aria-invalid': errors[n] ? (true as const) : undefined,
    'aria-describedby': errors[n] ? `apply-${n}-error` : undefined,
    onChange: (e: ChangeEvent<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>) =>
      clearError(n, e.currentTarget),
  });
  const fieldError = (n: FieldName) => {
    const text = errorText(n);
    return text ? (
      <p id={`apply-${n}-error`} className="rc-field-error rc-t-small">
        {text}
      </p>
    ) : null;
  };

  const door = students
    ? {
        name: t('ax-careers-door-students', { defaultValue: 'Students and graduates' }),
        lede: t('ax-apply-lede-students', {
          defaultValue: 'Apply for the summer internship and the two-year analyst program, or for Engineering.',
        }),
        who: t('ax-careers-prog-campus-who-r3', { defaultValue: 'University students in their last two years' }),
        what: t('ax-careers-prog-campus-what-r3', { defaultValue: 'Summer internship, then a two-year analyst program' }),
        when: t('ax-careers-prog-campus-when-r3', { defaultValue: 'From September. Internships start in June.' }),
      }
    : {
        name: t('ax-careers-door-experienced', { defaultValue: 'Experienced hires' }),
        lede: t('ax-apply-lede-experienced', { defaultValue: 'Apply to join a team in one of the six businesses.' }),
        who: t('ax-careers-prog-experienced-who-r3', { defaultValue: 'Bankers, investors and consultants' }),
        what: t('ax-careers-prog-experienced-what-r3', { defaultValue: 'A team in one business' }),
        when: t('ax-careers-prog-experienced-when-r3', { defaultValue: 'All year' }),
      };
  const facts = [
    { id: 'for', k: t('ax-careers-term-for', { defaultValue: 'For' }), v: door.who },
    { id: 'work', k: t('ax-careers-term-work', { defaultValue: 'Work' }), v: door.what },
    { id: 'when', k: t('ax-careers-term-when', { defaultValue: 'When' }), v: door.when },
    {
      id: 'where',
      k: t('ax-apply-term-where', { defaultValue: 'Where' }),
      v: t('ax-apply-where-value-r2', { defaultValue: 'Any of our twelve offices' }),
    },
  ];

  const formName = t('ax-apply-form-title', { defaultValue: 'Your application' });
  const programNames: Record<StudentProgram, string> = {
    campus: t('ax-apply-program-campus', { defaultValue: 'Internship and analyst program' }),
    engineering: t('ax-careers-prog-engineering', { defaultValue: 'Engineering' }),
  };
  const textField = (n: FieldName, area: string, label: string, props: Record<string, unknown> = {}) => (
    <div className={`rc-field rc-apply-f-${area}`}>
      <label htmlFor={`apply-${n}`}>{label}</label>
      <input
        id={`apply-${n}`}
        name={n}
        type="text"
        className="rc-glass rc-glass--field"
        required
        dir="auto"
        {...props}
        {...fieldProps(n)}
      />
      {fieldError(n)}
    </div>
  );

  return (
    <Tape axis={{ label: axes.careers }} className="rc-apply">
      {/* 1. The lead: the door's name, one sentence, and the facts of the program. */}
      <Panel
        size="screen"
        className="rc-apply-lead"
        labelledBy="rc-apply-title"
        tick={t('ax-careers-tick-lead', { defaultValue: 'Overview' })}
      >
        <Ink as="h1" id="rc-apply-title" className="rc-t-display rc-apply-h1">
          {door.name}
        </Ink>
        <div className="rc-apply-lead-foot">
          <p className="rc-t-body rc-apply-lede">{door.lede}</p>
          <dl className="rc-apply-facts">
            {facts.map((f) => (
              <div key={f.id}>
                <dt className="rc-t-body">{f.k}</dt>
                <dd className="rc-t-head">{f.v}</dd>
              </div>
            ))}
          </dl>
        </div>
      </Panel>

      {/* 2. The application. */}
      <Panel size="screen" className="rc-apply-formpanel" labelledBy="rc-apply-form-title" tick={formName}>
        <form
          className="rc-apply-form"
          id="apply-form"
          ref={formRef}
          aria-labelledby="rc-apply-form-title"
          noValidate
          onSubmit={onSubmit}
        >
          <div className="rc-apply-intro">
            <Ink as="h2" id="rc-apply-form-title" className="rc-t-section rc-apply-form-h">
              {formName}
            </Ink>
          </div>
          {textField('name', 'name', t('full-name', { defaultValue: 'Full name' }), { autoComplete: 'name' })}
          <div className="rc-field rc-apply-f-email">
            <label htmlFor="apply-email">{t('email', { defaultValue: 'Email' })}</label>
            <input
              id="apply-email"
              name="email"
              type="email"
              className="rc-glass rc-glass--field"
              autoComplete="email"
              required
              {...fieldProps('email')}
            />
            {fieldError('email')}
          </div>
          <div className="rc-field rc-apply-f-office">
            <label htmlFor="apply-office">
              {t('ax-apply-office', { defaultValue: 'Preferred office' })}{' '}
              <span className="rc-contact-optional">({t('optional', { defaultValue: 'optional' })})</span>
            </label>
            <select id="apply-office" name="office" className="rc-glass rc-glass--field" defaultValue="">
              <option value="">{t('ax-apply-office-any', { defaultValue: 'No preference' })}</option>
              {offices.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.city}
                </option>
              ))}
            </select>
          </div>
          <div className="rc-field rc-apply-f-business">
            <label htmlFor="apply-business">{t('ax-apply-business', { defaultValue: 'Business to start in' })}</label>
            <select
              id="apply-business"
              name="business"
              className="rc-glass rc-glass--field"
              required
              defaultValue=""
              {...fieldProps('business')}
            >
              <option value="">{t('ax-apply-business-choose', { defaultValue: 'Choose a business' })}</option>
              {BUSINESS_IDS.map((id) => (
                <option key={id} value={id}>
                  {businessName(t, id)}
                </option>
              ))}
            </select>
            {fieldError('business')}
          </div>
          {students ? (
            <>
              <div className="rc-field rc-apply-f-x1">
                <label htmlFor="apply-program">{t('ax-apply-program', { defaultValue: 'Program' })}</label>
                <select
                  id="apply-program"
                  name="program"
                  className="rc-glass rc-glass--field"
                  value={program}
                  onChange={(e) => setProgram(isProgram(e.target.value) ? e.target.value : 'campus')}
                >
                  {STUDENT_PROGRAMS.map((p) => (
                    <option key={p} value={p}>
                      {programNames[p]}
                    </option>
                  ))}
                </select>
              </div>
              {textField('school', 'x2', t('ax-apply-school', { defaultValue: 'School' }), {
                autoComplete: 'organization',
              })}
            </>
          ) : (
            <>
              {textField('employer', 'x1', t('ax-apply-employer', { defaultValue: 'Current employer' }), {
                autoComplete: 'organization',
              })}
              {textField('role', 'x2', t('ax-apply-role', { defaultValue: 'Role you are seeking' }), {
                autoComplete: 'organization-title',
              })}
            </>
          )}
          <div className="rc-field rc-apply-f-why">
            <label htmlFor="apply-why">{t('ax-apply-why', { defaultValue: 'Why this business?' })}</label>
            <textarea
              id="apply-why"
              name="why"
              className="rc-glass rc-glass--field"
              required
              dir="auto"
              {...fieldProps('why')}
            />
            {fieldError('why')}
          </div>
          <div className="rc-apply-f-submit">
            <button type="submit" className="rc-cta rc-cta--solid">
              <span className="rc-cta-label rc-t-head">{t('ax-apply-submit', { defaultValue: 'Submit application' })}</span>
            </button>
          </div>
          {/* The thanks has a cell of its own beside the button (below it on a phone): it moves nothing above it. */}
          <div role="status" className="rc-apply-status">
            {sent ? (
              <p id="apply-success" ref={successRef} className="rc-t-body rc-apply-success" tabIndex={-1}>
                {t('ax-apply-sent', { defaultValue: 'Thank you. We will reply by email within three weeks.' })}
              </p>
            ) : null}
          </div>
        </form>
      </Panel>
    </Tape>
  );
}
