//! Where a file of `public/` is fetched from: `asset()` of the site (`lib/storage/asset.ts`). Production's image has no
//! `public/music`, `models` or `sprites`; they are on the CDN, each folder under the hash of what is in it. A game asks
//! [`Start::asset`](crate::Start::asset) for the address of any such file.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The CDN, as `scripts/web-rs/play.ts` read it from the build.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Assets {
    pub base: String,
    /// By the folder's name under `public/`.
    pub versions: BTreeMap<String, String>,
}

impl Assets {
    /// The address of `path`, which begins with `/`. Without a CDN it is the path.
    pub fn of(&self, path: &str) -> String {
        if self.base.is_empty() {
            return path.to_owned();
        }
        let folder = path.split('/').nth(1).unwrap_or_default();
        match self.versions.get(folder).filter(|hash| !hash.is_empty()) {
            Some(hash) => [&self.base, "/static/", hash, path].concat(),
            None => [&self.base, path].concat(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `lib/storage/__tests__/asset-versions.test.ts` has it.
    #[test]
    fn a_versioned_folder_is_under_its_hash() {
        let none = Assets::default();
        assert_eq!(none.of("/models/scene.glb"), "/models/scene.glb");
        let versions = [("models".to_owned(), "abc".to_owned())].into();
        let cdn = Assets { base: "https://cdn.example.com".into(), versions };
        assert_eq!(cdn.of("/models/scene.glb"), "https://cdn.example.com/static/abc/models/scene.glb");
        assert_eq!(cdn.of("/library/upload.pdf"), "https://cdn.example.com/library/upload.pdf");
    }
}
