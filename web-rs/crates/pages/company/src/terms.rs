use leptos::prelude::*;

use super::legal::{LegalLayout, LegalSummaryBox, Summary};
use crate::i18n::use_t;
use crate::link::Link;

#[component]
pub fn TermsPage() -> impl IntoView {
    let t = use_t("pages");
    view! {
        <LegalLayout title=t.s("terms-title", "Terms of Use") updated_date=t.s("terms-updated-date", "June 11, 2025")>
            <LegalSummaryBox kind=Summary::Terms />
            <h2>{t.s("terms-h-acceptance", "1. Acceptance of Terms")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-acceptance",
                        "By accessing or using any RMHStudios website, product, or service (collectively, the “Services”), you agree to be bound by these Terms of Use (“Terms”). If you do not agree to these Terms, you may not use the Services. These Terms apply to all visitors, users, and others who access the Services.",
                    )}
            </p>
            <h2>{t.s("terms-h-description", "2. Description of Services")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-description",
                        "RMHStudios provides access to an early-stage platform encompassing RMHLink (a brain-computer interface research initiative), interactive experiences, media tools, and related digital products. The Services are provided on an “as available” basis and are subject to change without notice.",
                    )}
            </p>
            <h2>{t.s("terms-h-eligibility", "3. Eligibility")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-eligibility",
                        "You must be at least 18 years of age to use the Services. By using the Services you represent and warrant that you meet this requirement and that you have the legal capacity to enter into these Terms.",
                    )}
            </p>
            <h2>{t.s("terms-h-conduct", "4. User Conduct")}</h2>
            <p>{t.s("terms-p-conduct-intro", "You agree not to:")}</p>
            <ul>
                <li>
                    {t
                        .s(
                            "terms-conduct-1",
                            "Use the Services for any unlawful purpose or in violation of any applicable law or regulation.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "terms-conduct-2",
                            "Attempt to gain unauthorised access to any portion of the Services or any related systems or networks.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "terms-conduct-3",
                            "Transmit any harmful, offensive, or disruptive content through the Services.",
                        )}
                </li>
                <li>
                    {t.s("terms-conduct-4", "Reverse engineer, decompile, or disassemble any part of the Services.")}
                </li>
                <li>
                    {t
                        .s(
                            "terms-conduct-5",
                            "Use automated means (bots, scrapers, crawlers) to access or collect data from the Services without prior written consent.",
                        )}
                </li>
                <li>
                    {t.s("terms-conduct-6", "Interfere with or disrupt the integrity or performance of the Services.")}
                </li>
            </ul>
            <h2>{t.s("terms-h-ip", "5. Intellectual Property")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-ip",
                        "All content, features, and functionality of the Services — including but not limited to text, graphics, logos, icons, images, audio clips, 3D models, software, and the overall look and feel — are the exclusive property of RMHStudios or its licensors and are protected by applicable intellectual property laws. You may not reproduce, distribute, modify, create derivative works of, publicly display, or exploit any such content without our express prior written permission.",
                    )}
            </p>
            <h2>{t.s("terms-h-beta", "6. Early Access & Beta Features")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-beta",
                        "Certain features of the Services, including RMHLink, are in early access or beta. These features are provided without warranty of any kind and may be modified, suspended, or discontinued at any time. Your use of early access features is entirely at your own risk.",
                    )}
            </p>
            <h2>{t.s("terms-h-privacy", "7. Privacy")}</h2>
            <p>
                {t.s("terms-p-privacy-before-link", "Your use of the Services is also governed by our")} {" "}
                <Link to="/privacy">{t.s("terms-privacy-link", "Privacy Policy")}</Link>
                {t
                    .s(
                        "terms-p-privacy-after-link",
                        ", which is incorporated into these Terms by reference. Please review it carefully.",
                    )}
            </p>
            <h2>{t.s("terms-h-disclaimers", "8. Disclaimers")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-disclaimers",
                        "THE SERVICES ARE PROVIDED “AS IS” AND “AS AVAILABLE” WITHOUT WARRANTIES OF ANY KIND, WHETHER EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO IMPLIED WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, AND NON-INFRINGEMENT. RMHSTUDIOS DOES NOT WARRANT THAT THE SERVICES WILL BE UNINTERRUPTED, ERROR-FREE, OR SECURE.",
                    )}
            </p>
            <h2>{t.s("terms-h-liability", "9. Limitation of Liability")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-liability",
                        "TO THE MAXIMUM EXTENT PERMITTED BY APPLICABLE LAW, RMHSTUDIOS AND ITS OFFICERS, DIRECTORS, EMPLOYEES, AND AGENTS SHALL NOT BE LIABLE FOR ANY INDIRECT, INCIDENTAL, SPECIAL, CONSEQUENTIAL, OR PUNITIVE DAMAGES ARISING OUT OF OR RELATED TO YOUR USE OF THE SERVICES, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGES.",
                    )}
            </p>
            <h2>{t.s("terms-h-governing-law", "10. Governing Law")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-governing-law",
                        "These Terms shall be governed by and construed in accordance with the laws of the jurisdiction in which RMHStudios is registered, without regard to its conflict of law provisions.",
                    )}
            </p>
            <h2>{t.s("terms-h-changes", "11. Changes to These Terms")}</h2>
            <p>
                {t
                    .s(
                        "terms-p-changes",
                        "We reserve the right to modify these Terms at any time. Changes will be effective immediately upon posting. Your continued use of the Services after any changes constitutes your acceptance of the new Terms. We encourage you to review these Terms periodically.",
                    )}
            </p>
            <h2>{t.s("terms-h-contact", "12. Contact")}</h2>
            <p>
                {t.s("terms-p-contact-before", "If you have questions about these Terms, please contact us at")} {" "}
                <strong>{"legal@rmhstudios.com"}</strong> {"."}
            </p>
        </LegalLayout>
    }
}
