use leptos::prelude::*;

use super::Year;
use super::legal::LegalLayout;
use crate::i18n::use_t;
use crate::link::Link;

#[component]
pub fn CopyrightPage() -> impl IntoView {
    let t = use_t("pages");
    let year = use_context::<Year>().map_or(0, |y| y.0);
    view! {
        <LegalLayout
            title=t.s("copyright-title", "Copyright Notice")
            updated_date=t.s("copyright-updated-date", "June 11, 2025")
        >
            <h2>{t.s("copyright-ownership-heading", "Ownership")}</h2>
            <p>
                {t
                    .with(
                        "copyright-ownership-body",
                        "Copyright © {{year}} RMHStudios. All rights reserved. The name “RMHStudios”, the name “RMHLink”, the RMHStudios logo, and all associated branding are trademarks or registered trademarks of RMHStudios.",
                        &[("year", &year)],
                    )}
            </p>
            <h2>{t.s("copyright-protected-works-heading", "Protected Works")}</h2>
            <p>
                {t
                    .s(
                        "copyright-protected-works-body",
                        "All content made available through the RMHStudios Services — including but not limited to text, graphics, user interface designs, logos, icons, photographs, audio clips, video clips, 3D models, written descriptions, software code, and the overall look and feel of the Services — is protected by copyright, trade dress, and other intellectual property laws of the relevant jurisdiction.",
                    )}
            </p>
            <h2>{t.s("copyright-permitted-use-heading", "Permitted Use")}</h2>
            <p>
                {t
                    .s(
                        "copyright-permitted-use-body",
                        "You may access and view content on the Services for your personal, non-commercial use only. You may share links to pages on the Services, provided the links do not imply any endorsement or affiliation beyond what is expressly stated.",
                    )}
            </p>
            <h2>{t.s("copyright-restrictions-heading", "Restrictions")}</h2>
            <p>
                {t
                    .s(
                        "copyright-restrictions-intro",
                        "Without express prior written permission from RMHStudios, you may not:",
                    )}
            </p>
            <ul>
                <li>
                    {t
                        .s(
                            "copyright-restriction-1",
                            "Reproduce, publish, or distribute any content from the Services in any medium.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-restriction-2",
                            "Create derivative works based on content from the Services, including adaptations, translations, or modifications.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-restriction-3",
                            "Use any RMHStudios trademark, logo, or trade name in any manner that could cause confusion, imply false endorsement, or disparage RMHStudios.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-restriction-4",
                            "Frame or mirror any part of the Services on any other website or application without our prior written consent.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-restriction-5",
                            "Use automated tools to extract, scrape, or reproduce any content from the Services at scale.",
                        )}
                </li>
            </ul>
            <h2>{t.s("copyright-third-party-heading", "Third-Party Content")}</h2>
            <p>
                {t
                    .s(
                        "copyright-third-party-body",
                        "Some content displayed on the Services may be owned by third parties and is used under licence or with permission. Such content remains the property of the respective owners. RMHStudios makes no claim to ownership of third-party content.",
                    )}
            </p>
            <p>
                {t
                    .s(
                        "copyright-third-party-credits",
                        "The authors and licences of the pictures, fonts, sounds and code we use are listed in",
                    )} {" "} <Link to="/credits">{t.s("copyright-third-party-credits-link", "Credits")}</Link> {"."}
            </p>
            <h2>{t.s("copyright-dmca-heading", "DMCA & Copyright Complaints")}</h2>
            <p>
                {t
                    .s(
                        "copyright-dmca-intro",
                        "If you believe that your copyrighted work has been reproduced on the Services in a way that constitutes copyright infringement, please send a notice containing the following information to",
                    )} {" "} <strong>{"legal@rmhstudios.com"}</strong> {":"}
            </p>
            <ul>
                <li>
                    {t
                        .s(
                            "copyright-dmca-item-1",
                            "A description of the copyrighted work you claim has been infringed.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-dmca-item-2",
                            "A description of where the allegedly infringing material is located on the Services, sufficient for us to locate it.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-dmca-item-3",
                            "Your contact information, including name, address, telephone number, and email address.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-dmca-item-4",
                            "A statement that you have a good-faith belief that the disputed use is not authorised by the copyright owner, its agent, or the law.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-dmca-item-5",
                            "A statement, made under penalty of perjury, that the information in your notice is accurate and that you are the copyright owner or authorised to act on the copyright owner's behalf.",
                        )}
                </li>
                <li>
                    {t
                        .s(
                            "copyright-dmca-item-6",
                            "An electronic or physical signature of the copyright owner or authorised agent.",
                        )}
                </li>
            </ul>
            <h2>{t.s("copyright-contact-heading", "Contact")}</h2>
            <p>
                {t.s("copyright-contact-body", "For all copyright-related enquiries, please contact")} {" "}
                <strong>{"legal@rmhstudios.com"}</strong> {"."}
            </p>
        </LegalLayout>
    }
}
