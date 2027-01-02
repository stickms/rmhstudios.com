//! What a mail of the site looks like, as the build knows it.

#[derive(Clone, Default, serde::Deserialize)]
pub struct Theme {
    pub page: String,
    pub card: String,
    pub ink: String,
    pub muted: String,
    pub border: String,
    pub subtle: String,
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Themes {
    pub light: Theme,
    pub dark: Theme,
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Accent {
    pub light: String,
    pub dark: String,
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Accents {
    pub ink: Accent,
    pub success: Accent,
    pub danger: Accent,
}

/// `BRAND` (lib/email/brand.ts), as the build knows it.
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Brand {
    pub name: String,
    pub logo_path: String,
    pub logo_alt: String,
    pub font_stack: String,
    pub themes: Themes,
    pub accents: Accents,
    pub radius: u32,
}
