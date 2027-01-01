import { createFileRoute, Link } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { useTranslation } from 'react-i18next';
import { LegalSummaryBox } from '@/components/access/LegalSummaryBox';
import { LegalLayout } from '@/components/lockdown/LegalLayout';

export const Route = createFileRoute('/_site/privacy')({
  // Static text: the first load ships no JavaScript (lib/static-document.ts).
  staticData: { staticDocument: true },
  head: () => ({
    meta: buildMeta({
      title: 'Privacy Policy | RMH Studios',
      description:
        'What personal data RMH Studios collects, how it is used and stored, and the rights you have over it.',
      path: '/privacy',
    }),
    links: [buildCanonical('/privacy')],
  }),
  component: PrivacyPage,
});

function PrivacyPage() {
  const { t } = useTranslation('pages');
  return (
    <LegalLayout
      title={t('privacy-title', { defaultValue: 'Privacy Policy' })}
      updatedDate={t('privacy-updated-date-2027-01', { defaultValue: 'January 1, 2027' })}
    >
      <LegalSummaryBox kind="privacy" />
      <h2>{t('privacy-s1-heading', { defaultValue: '1. Overview' })}</h2>
      <p>
        {t('privacy-s1-body', {
          defaultValue:
            'RMHStudios (“we”, “us”, or “our”) is committed to protecting your personal information. This Privacy Policy explains what data we collect, how we use it, and your rights regarding that data when you use our Services.',
        })}
      </p>

      <h2>{t('privacy-s2-heading', { defaultValue: '2. Information We Collect' })}</h2>
      <p>
        {t('privacy-s2-intro', {
          defaultValue: 'We may collect the following categories of information:',
        })}
      </p>
      <ul>
        <li>
          <strong>
            {t('privacy-s2-direct-label', { defaultValue: 'Information you provide directly' })}
          </strong>
          {t('privacy-s2-direct-body', {
            defaultValue:
              ' — such as your name, email address, or any other information you submit when requesting early access, contacting us, or creating an account.',
          })}
        </li>
        <li>
          <strong>{t('privacy-s2-usage-label', { defaultValue: 'Usage data' })}</strong>
          {t('privacy-s2-usage-body', {
            defaultValue:
              ' — including pages visited, features used, time spent on the Services, referring URLs, and device identifiers.',
          })}
        </li>
        <li>
          <strong>{t('privacy-s2-technical-label', { defaultValue: 'Technical data' })}</strong>
          {t('privacy-s2-technical-body', {
            defaultValue:
              ' — such as IP address, browser type and version, operating system, and screen resolution.',
          })}
        </li>
        <li>
          <strong>
            {t('privacy-s2-cookies-label', { defaultValue: 'Cookies and similar technologies' })}
          </strong>
          {' — see our '}
          <Link to="/cookies">
            {t('privacy-s2-cookie-policy-link', { defaultValue: 'Cookie Policy' })}
          </Link>
          {t('privacy-s2-cookies-suffix', { defaultValue: ' for details.' })}
        </li>
      </ul>

      <h3>
        {t('privacy-im-heading', {
          defaultValue:
            'Industrial Messiah: what the game can send',
        })}
      </h3>
      <p>
        {t('privacy-im-intro', {
          defaultValue:
            'Our game Industrial Messiah sends nothing of the following unless you switch it on in the game. Crash reports have one switch and play statistics another. Neither has a field for an account, a token, an id that could follow you, an address, a world or a player’s name.',
        })}
      </p>
      <p>
        {t('privacy-im-crash', {
          defaultValue:
            'Crash reports, sent after a game that broke off or after an error: the game’s version and commit, your operating system, processor, graphics card, graphics driver and graphics preset, how long the game had run, and the error messages with the places in the game’s code where they happened. Error messages are sent as the game logged them. Before we store a report, we remove user folder names, e-mail addresses and network addresses from it.',
        })}
      </p>
      <p>
        {t('privacy-im-kept', {
          defaultValue:
            'Reports of the same error are counted together, with the newest one kept. We delete it all at most 90 days after that error was last reported.',
        })}
      </p>
      <p>
        {t('privacy-im-play', {
          defaultValue:
            'Play statistics, sent after a session: the game’s version and commit, your operating system and graphics preset, how many minutes you played, the average frame rate and that of the slowest one in a hundred frames, how many played together, which garden you were in, and the steps of the guide you finished with the playing time each took.',
        })}
      </p>
      <p>
        {t('privacy-im-play-kept', {
          defaultValue:
            'We keep no record of a single session. It is added to totals for its day, version and preset, and the guide’s steps to counts of playing time. Your operating system and the commit are not kept. Totals are deleted after 400 days.',
        })}
      </p>      <p>
        {t('privacy-im-ip', {
          defaultValue:
            'Your IP address is used only in memory, to limit how much can be sent from it. We do not store it with what is sent or write it to our application logs.',
        })}
      </p>

      <h2>{t('privacy-s3-heading', { defaultValue: '3. How We Use Your Information' })}</h2>
      <p>{t('privacy-s3-intro', { defaultValue: 'We use the information we collect to:' })}</p>
      <ul>
        <li>
          {t('privacy-s3-item1', {
            defaultValue: 'Provide, maintain, and improve the Services.',
          })}
        </li>
        <li>
          {t('privacy-s3-item2', {
            defaultValue:
              'Process early-access requests and communicate with you about your access status.',
          })}
        </li>
        <li>
          {t('privacy-s3-item3', {
            defaultValue: 'Understand how the Services are used so we can improve them.',
          })}
        </li>
        <li>
          {t('privacy-s3-item4', {
            defaultValue: 'Detect, prevent, and address security incidents and abuse.',
          })}
        </li>
        <li>
          {t('privacy-s3-item5', { defaultValue: 'Comply with applicable legal obligations.' })}
        </li>
        <li>
          {t('privacy-s3-item6', {
            defaultValue: 'Send you product updates and announcements, where you have opted in.',
          })}
        </li>
      </ul>

      <h2>
        {t('privacy-s4-heading', {
          defaultValue: '4. Legal Basis for Processing (EEA / UK Users)',
        })}
      </h2>
      <p>
        {t('privacy-s4-body', {
          defaultValue:
            'If you are located in the European Economic Area or the United Kingdom, our legal bases for processing your personal data include: your consent, the performance of a contract with you, compliance with a legal obligation, and our legitimate interests (such as improving our Services and preventing fraud), where such interests are not overridden by your rights.',
        })}
      </p>

      <h2>{t('privacy-s5-heading', { defaultValue: '5. Data Sharing' })}</h2>
      <p>
        {t('privacy-s5-intro', {
          defaultValue: 'We do not sell your personal data. We may share your information with:',
        })}
      </p>
      <ul>
        <li>
          <strong>
            {t('privacy-s5-providers-label', { defaultValue: 'Service providers' })}
          </strong>
          {t('privacy-s5-providers-body', {
            defaultValue:
              ' — trusted third parties that help us operate the Services (e.g., hosting, analytics, email delivery), bound by appropriate data processing agreements.',
          })}
        </li>
        <li>
          <strong>
            {t('privacy-s5-authorities-label', { defaultValue: 'Legal authorities' })}
          </strong>
          {t('privacy-s5-authorities-body', {
            defaultValue:
              ' — when required by law, legal process, or to protect the rights and safety of RMHStudios, our users, or the public.',
          })}
        </li>
        <li>
          <strong>
            {t('privacy-s5-transfers-label', { defaultValue: 'Business transfers' })}
          </strong>
          {t('privacy-s5-transfers-body', {
            defaultValue:
              ' — in connection with a merger, acquisition, or sale of assets, subject to standard confidentiality protections.',
          })}
        </li>
      </ul>

      <h2>{t('privacy-s6-heading', { defaultValue: '6. Data Retention' })}</h2>
      <p>
        {t('privacy-s6-body', {
          defaultValue:
            'We retain personal data for as long as necessary to fulfil the purposes outlined in this Policy, comply with legal obligations, resolve disputes, and enforce our agreements. When data is no longer needed, we securely delete or anonymise it.',
        })}
      </p>

      <h2>{t('privacy-s7-heading', { defaultValue: '7. Your Rights' })}</h2>
      <p>
        {t('privacy-s7-body', {
          defaultValue:
            'Depending on your jurisdiction, you may have the right to access, correct, delete, or restrict processing of your personal data, as well as the right to data portability and the right to object to certain processing. To exercise any of these rights, contact us at',
        })}{' '}
        <strong>privacy@rmhstudios.com</strong>.
      </p>

      <h2>{t('privacy-s8-heading', { defaultValue: '8. Data Security' })}</h2>
      <p>
        {t('privacy-s8-body', {
          defaultValue:
            'We implement appropriate technical and organisational measures to protect your data against unauthorised access, alteration, disclosure, or destruction. However, no method of transmission over the internet is 100% secure.',
        })}
      </p>

      <h2>{t('privacy-s9-heading', { defaultValue: '9. International Transfers' })}</h2>
      <p>
        {t('privacy-s9-body', {
          defaultValue:
            'Your data may be transferred to and processed in countries other than your country of residence. We take steps to ensure that such transfers comply with applicable data protection law, including the use of standard contractual clauses where required.',
        })}
      </p>

      <h2>{t('privacy-s10-heading', { defaultValue: "10. Children's Privacy" })}</h2>
      <p>
        {t('privacy-s10-body', {
          defaultValue:
            'The Services are not directed at individuals under 18 years of age. We do not knowingly collect personal data from minors. If you believe we have inadvertently collected such data, please contact us immediately.',
        })}
      </p>

      <h2>{t('privacy-s11-heading', { defaultValue: '11. Changes to This Policy' })}</h2>
      <p>
        {t('privacy-s11-body', {
          defaultValue:
            'We may update this Privacy Policy from time to time. We will post the updated policy on this page and revise the “Last updated” date. For material changes, we will make reasonable efforts to notify you.',
        })}
      </p>

      <h2>{t('privacy-s12-heading', { defaultValue: '12. Contact' })}</h2>
      <p>
        {t('privacy-s12-body', { defaultValue: 'For privacy-related enquiries, please contact' })}{' '}
        <strong>privacy@rmhstudios.com</strong>.
      </p>
    </LegalLayout>
  );
}
