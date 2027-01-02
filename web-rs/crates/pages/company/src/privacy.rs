use leptos::prelude::*;

use super::legal::{LegalLayout, LegalSummaryBox, Summary};
use crate::i18n::use_t;
use crate::link::Link;

#[component]
pub fn PrivacyPage() -> impl IntoView {
    let t = use_t("pages");
    view! {
        <LegalLayout
            title=t.s("privacy-title", "Privacy Policy")
            updated_date=t.s("privacy-updated-date-2027-01", "January 1, 2027")
        >
            <LegalSummaryBox kind=Summary::Privacy />
            <h2>{t.s("privacy-s1-heading", "1. Overview")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s1-body",
                        "RMHStudios (“we”, “us”, or “our”) is committed to protecting your personal information. This Privacy Policy explains what data we collect, how we use it, and your rights regarding that data when you use our Services.",
                    )}
            </p>
            <h2>{t.s("privacy-s2-heading", "2. Information We Collect")}</h2>
            <p>{t.s("privacy-s2-intro", "We may collect the following categories of information:")}</p>
            <ul>
                <li>
                    <strong>{t.s("privacy-s2-direct-label", "Information you provide directly")}</strong>
                    {t
                        .s(
                            "privacy-s2-direct-body",
                            " — such as your name, email address, or any other information you submit when requesting early access, contacting us, or creating an account.",
                        )}
                </li>
                <li>
                    <strong>{t.s("privacy-s2-usage-label", "Usage data")}</strong>
                    {t
                        .s(
                            "privacy-s2-usage-body",
                            " — including pages visited, features used, time spent on the Services, referring URLs, and device identifiers.",
                        )}
                </li>
                <li>
                    <strong>{t.s("privacy-s2-technical-label", "Technical data")}</strong>
                    {t
                        .s(
                            "privacy-s2-technical-body",
                            " — such as IP address, browser type and version, operating system, and screen resolution.",
                        )}
                </li>
                <li>
                    <strong>{t.s("privacy-s2-cookies-label", "Cookies and similar technologies")}</strong>
                    {" — see our "}
                    <Link to="/cookies">{t.s("privacy-s2-cookie-policy-link", "Cookie Policy")}</Link>
                    {t.s("privacy-s2-cookies-suffix", " for details.")}
                </li>
            </ul>
            <h3>
                {t.s(
                    "privacy-im-heading",
                    "Industrial Messiah: what the game can send",
                )}
            </h3>
            <p>
                {t.s(
                    "privacy-im-intro",
                    "Our game Industrial Messiah sends nothing of the following unless you switch it on in the game. Crash reports have one switch and play statistics another. Neither has a field for an account, a token, an id that could follow you, an address, a world or a player’s name.",
                )}
            </p>
            <p>
                {t.s(
                    "privacy-im-crash",
                    "Crash reports, sent after a game that broke off or after an error: the game’s version and commit, your operating system, processor, graphics card, graphics driver and graphics preset, how long the game had run, and the error messages with the places in the game’s code where they happened. Error messages are sent as the game logged them. Before we store a report, we remove user folder names, e-mail addresses and network addresses from it.",
                )}
            </p>
            <p>
                {t.s(
                    "privacy-im-kept",
                    "Reports of the same error are counted together, with the newest one kept. We delete it all at most 90 days after that error was last reported.",
                )}
            </p>
            <p>
                {t.s(
                    "privacy-im-play",
                    "Play statistics, sent after a session: the game’s version and commit, your operating system and graphics preset, how many minutes you played, the average frame rate and that of the slowest one in a hundred frames, how many played together, which garden you were in, and the steps of the guide you finished with the playing time each took.",
                )}
            </p>
            <p>
                {t.s(
                    "privacy-im-play-kept",
                    "We keep no record of a single session. It is added to totals for its day, version and preset, and the guide’s steps to counts of playing time. Your operating system and the commit are not kept. Totals are deleted after 400 days.",
                )}
            </p>
            <p>
                {t.s(
                    "privacy-im-ip",
                    "Your IP address is used only in memory, to limit how much can be sent from it. We do not store it with what is sent or write it to our application logs.",
                )}
            </p>
            <h2>{t.s("privacy-s3-heading", "3. How We Use Your Information")}</h2>
            <p>{t.s("privacy-s3-intro", "We use the information we collect to:")}</p>
            <ul>
                <li>{t.s("privacy-s3-item1", "Provide, maintain, and improve the Services.")}</li>
                <li>
                    {t
                        .s(
                            "privacy-s3-item2",
                            "Process early-access requests and communicate with you about your access status.",
                        )}
                </li>
                <li>{t.s("privacy-s3-item3", "Understand how the Services are used so we can improve them.")}</li>
                <li>{t.s("privacy-s3-item4", "Detect, prevent, and address security incidents and abuse.")}</li>
                <li>{t.s("privacy-s3-item5", "Comply with applicable legal obligations.")}</li>
                <li>
                    {t.s("privacy-s3-item6", "Send you product updates and announcements, where you have opted in.")}
                </li>
            </ul>
            <h2>{t.s("privacy-s4-heading", "4. Legal Basis for Processing (EEA / UK Users)")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s4-body",
                        "If you are located in the European Economic Area or the United Kingdom, our legal bases for processing your personal data include: your consent, the performance of a contract with you, compliance with a legal obligation, and our legitimate interests (such as improving our Services and preventing fraud), where such interests are not overridden by your rights.",
                    )}
            </p>
            <h2>{t.s("privacy-s5-heading", "5. Data Sharing")}</h2>
            <p>{t.s("privacy-s5-intro", "We do not sell your personal data. We may share your information with:")}</p>
            <ul>
                <li>
                    <strong>{t.s("privacy-s5-providers-label", "Service providers")}</strong>
                    {t
                        .s(
                            "privacy-s5-providers-body",
                            " — trusted third parties that help us operate the Services (e.g., hosting, analytics, email delivery), bound by appropriate data processing agreements.",
                        )}
                </li>
                <li>
                    <strong>{t.s("privacy-s5-authorities-label", "Legal authorities")}</strong>
                    {t
                        .s(
                            "privacy-s5-authorities-body",
                            " — when required by law, legal process, or to protect the rights and safety of RMHStudios, our users, or the public.",
                        )}
                </li>
                <li>
                    <strong>{t.s("privacy-s5-transfers-label", "Business transfers")}</strong>
                    {t
                        .s(
                            "privacy-s5-transfers-body",
                            " — in connection with a merger, acquisition, or sale of assets, subject to standard confidentiality protections.",
                        )}
                </li>
            </ul>
            <h2>{t.s("privacy-s6-heading", "6. Data Retention")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s6-body",
                        "We retain personal data for as long as necessary to fulfil the purposes outlined in this Policy, comply with legal obligations, resolve disputes, and enforce our agreements. When data is no longer needed, we securely delete or anonymise it.",
                    )}
            </p>
            <h2>{t.s("privacy-s7-heading", "7. Your Rights")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s7-body",
                        "Depending on your jurisdiction, you may have the right to access, correct, delete, or restrict processing of your personal data, as well as the right to data portability and the right to object to certain processing. To exercise any of these rights, contact us at",
                    )} {" "} <strong>{"privacy@rmhstudios.com"}</strong> {"."}
            </p>
            <h2>{t.s("privacy-s8-heading", "8. Data Security")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s8-body",
                        "We implement appropriate technical and organisational measures to protect your data against unauthorised access, alteration, disclosure, or destruction. However, no method of transmission over the internet is 100% secure.",
                    )}
            </p>
            <h2>{t.s("privacy-s9-heading", "9. International Transfers")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s9-body",
                        "Your data may be transferred to and processed in countries other than your country of residence. We take steps to ensure that such transfers comply with applicable data protection law, including the use of standard contractual clauses where required.",
                    )}
            </p>
            <h2>{t.s("privacy-s10-heading", "10. Children's Privacy")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s10-body",
                        "The Services are not directed at individuals under 18 years of age. We do not knowingly collect personal data from minors. If you believe we have inadvertently collected such data, please contact us immediately.",
                    )}
            </p>
            <h2>{t.s("privacy-s11-heading", "11. Changes to This Policy")}</h2>
            <p>
                {t
                    .s(
                        "privacy-s11-body",
                        "We may update this Privacy Policy from time to time. We will post the updated policy on this page and revise the “Last updated” date. For material changes, we will make reasonable efforts to notify you.",
                    )}
            </p>
            <h2>{t.s("privacy-s12-heading", "12. Contact")}</h2>
            <p>
                {t.s("privacy-s12-body", "For privacy-related enquiries, please contact")} {" "}
                <strong>{"privacy@rmhstudios.com"}</strong> {"."}
            </p>
        </LegalLayout>
    }
}
