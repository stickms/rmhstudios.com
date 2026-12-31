//! Where things are kept and what their addresses are (`lib/storage/keys.ts`). `cdn` is `Build::cdn`: the public
//! address of the store, or nothing where the site serves the files itself.

pub const FEED_IMAGES: &str = "rmharks/";
pub const PERSONA_AVATARS: &str = "personas/avatars/";
pub const USER_AVATARS: &str = "user-avatars/";
pub const USER_BANNERS: &str = "user-banners/";
pub const VIBE_THUMBS: &str = "vibe-thumbs/";
pub const BUILD_COVERS: &str = "build-covers/";
pub const CURATED_BUILDS: &str = "curated-builds/";
pub const ALBUMS: &str = "albums/";
pub const BLOG_MEDIA: &str = "blog/";

/// `isSafeFilename`. **Ask it of every name that came from outside before it becomes a key.**
pub fn is_safe_filename(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// `isSafeAlbumPath`.
pub fn is_safe_album_path(path: &str) -> bool {
    !path.is_empty() && path.split('/').all(is_safe_filename)
}

/// `contentTypeForFilename`.
pub fn content_type(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or_else(String::new, |(_, ext)| ext.to_ascii_lowercase());
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        _ => "application/octet-stream",
    }
}

/// `withImageDimensions`: `name.webp` to `name-1200x800.webp`.
pub fn with_dimensions(name: &str, width: u32, height: u32) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 && (1..=99_999).contains(&width) && (1..=99_999).contains(&height) => {
            format!("{}-{width}x{height}{}", &name[..dot], &name[dot..])
        }
        _ => name.to_owned(),
    }
}

/// The address of `name` under `prefix`: the store's where it has a public one, else the site's route `proxy`.
fn url(cdn: &str, prefix: &str, proxy: &str, name: &str) -> String {
    let cdn = cdn.trim_end_matches('/');
    if cdn.is_empty() { format!("{proxy}{name}") } else { format!("{cdn}/{prefix}{name}") }
}

/// `bannerSourceKey`: where the picture a banner was cut from is kept, under a name only the server can make.
pub fn banner_source(secret: &str, rendition: &str) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    mac.update(format!("banner-source:{rendition}").as_bytes());
    let name: String = mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
    format!("user-banner-sources/{name}.webp")
}

pub fn feed_image_url(cdn: &str, name: &str) -> String {
    url(cdn, FEED_IMAGES, "/api/feed/image/", name)
}

pub fn persona_avatar_url(cdn: &str, name: &str) -> String {
    url(cdn, PERSONA_AVATARS, "/api/personas/avatar/", name)
}

pub fn user_avatar_url(cdn: &str, name: &str) -> String {
    url(cdn, USER_AVATARS, "/api/profile/avatar/", name)
}

pub fn user_banner_url(cdn: &str, name: &str) -> String {
    url(cdn, USER_BANNERS, "/api/profile/banner/", name)
}

pub fn blog_media_url(cdn: &str, name: &str) -> String {
    url(cdn, BLOG_MEDIA, "/api/blog/media/", name)
}

/// `albumAssetUrl`, of a key.
pub fn album_asset_url(cdn: &str, key: &str) -> String {
    url(cdn, ALBUMS, "/api/albums/asset/", key.strip_prefix(ALBUMS).unwrap_or(key))
}

/// The file's name in one of the two forms of address, if it is one.
fn filename<'a>(cdn: &str, prefix: &str, proxy: &str, address: &'a str) -> Option<&'a str> {
    let cdn = cdn.trim_end_matches('/');
    let name = address.strip_prefix(proxy).or_else(|| {
        if cdn.is_empty() {
            return None;
        }
        address.strip_prefix(cdn)?.strip_prefix('/')?.strip_prefix(prefix)
    })?;
    is_safe_filename(name).then_some(name)
}

pub fn feed_image_filename<'a>(cdn: &str, address: &'a str) -> Option<&'a str> {
    filename(cdn, FEED_IMAGES, "/api/feed/image/", address)
}

pub fn user_avatar_filename<'a>(cdn: &str, address: &'a str) -> Option<&'a str> {
    filename(cdn, USER_AVATARS, "/api/profile/avatar/", address)
}

pub fn user_banner_filename<'a>(cdn: &str, address: &'a str) -> Option<&'a str> {
    filename(cdn, USER_BANNERS, "/api/profile/banner/", address)
}

/// `ownsFeedImageUrl`: the name begins with the member's id. **What says that a member may use or delete a picture.**
pub fn owns_feed_image(cdn: &str, address: &str, member: &str) -> bool {
    feed_image_filename(cdn, address).is_some_and(|name| name.starts_with(&format!("{member}-")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_leave_its_folder() {
        for bad in ["", ".", "..", "a/b", "a\\b", "a%2f", "é", "a b"] {
            assert!(!is_safe_filename(bad), "{bad}");
        }
        assert!(is_safe_filename("u1-2-3-10x20.webp"));
        assert!(!is_safe_album_path("a/../b") && !is_safe_album_path("/a") && is_safe_album_path("a/b.png"));
    }

    #[test]
    fn whose_picture_it_is() {
        assert!(owns_feed_image("", "/api/feed/image/me-1.webp", "me"));
        assert!(owns_feed_image("https://c.test", "https://c.test/rmharks/me-1.webp", "me"));
        for other in ["/api/feed/image/you-1.webp", "https://evil.test/rmharks/me-1.webp", "/api/feed/image/me-1/x"] {
            assert!(!owns_feed_image("https://c.test", other, "me"), "{other}");
        }
        assert_eq!(with_dimensions("a.webp", 3, 4), "a-3x4.webp");
    }
}
