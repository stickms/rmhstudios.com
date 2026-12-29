//! What the notifications tape is made of: which rows are one group, where each leads, and a notice's sentence filled.

use crate::calc::html::esc;

/// Likes, reposts and follows of the same thing are one row; the rest keep their own words (`groupNotifications`).
pub fn group_key(kind: &str, entity_type: &str, entity: &str, id: &str, by_someone: bool) -> String {
    if by_someone && matches!(kind, "LIKE" | "REPOST" | "FOLLOW") {
        format!("{kind}:{entity_type}:{entity}")
    } else {
        format!("single:{id}")
    }
}

/// Where a row without a stored link leads (`resolveLink`).
pub fn destination(entity_type: &str, entity: &str, handle: Option<&str>) -> Option<String> {
    let some = |id: &str| (!id.is_empty()).then(|| id.to_owned());
    Some(match entity_type {
        "rmhark" => format!("/u/{}/post/{}", handle.unwrap_or("_"), some(entity)?),
        "user" => format!("/u/{}", handle.map_or_else(|| some(entity), |h| Some(h.to_owned()))?),
        "achievement" => "/progress?tab=achievements".into(),
        "level" => "/progress".into(),
        "membership" => "/store?tab=membership".into(),
        "ride" | "ride_message" => "/rmh-cars/ride".into(),
        "ride_request" => "/rmh-cars/drive".into(),
        "ladder_job" => some(entity).map_or_else(|| "/rmhladder/jobs".into(), |id| format!("/rmhladder/jobs/{id}")),
        "moderation" | "strike" => "/settings/account-status".into(),
        _ => return None,
    })
}

/// The template's `{{name}}`s replaced by what `value` answers (markup, already safe), the rest escaped. None when one
/// has no value: the row then says its stored English.
pub fn sentence(template: &str, value: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut parts = template.split("{{");
    let mut out = esc(parts.next().unwrap_or_default()).to_string();
    for part in parts {
        let (name, rest) = part.split_once("}}")?;
        out += &value(name.trim())?;
        out += &esc(rest);
    }
    Some(out.trim().to_owned())
}

/// The game a patch note's or guide's link names (`gameIdOfLink`).
pub fn game_of(link: &str) -> Option<&str> {
    let (id, rest) = link.strip_prefix("/games/")?.split_once('/')?;
    (rest.starts_with("updates") || rest.starts_with("guides/")).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_likes_reposts_and_follows_fold() {
        assert_eq!(group_key("LIKE", "rmhark", "p", "1", true), group_key("LIKE", "rmhark", "p", "2", true));
        assert_ne!(group_key("REPLY", "rmhark", "p", "1", true), group_key("REPLY", "rmhark", "p", "2", true));
        assert_eq!(group_key("FOLLOW", "user", "u", "9", false), "single:9");
    }

    #[test]
    fn a_sentence_is_filled_or_not_said() {
        let said = sentence("<b> {{name}} {{ n }}", |k| (k == "name").then(|| "Ada".into()).or(Some("2".into())));
        assert_eq!(said.as_deref(), Some("&lt;b&gt; Ada 2"));
        assert_eq!(sentence("{{gone}}", |_| None), None);
    }

    #[test]
    fn links_are_derived_as_react_derives_them() {
        assert_eq!(destination("rmhark", "p1", None).as_deref(), Some("/u/_/post/p1"));
        assert_eq!(destination("user", "u1", Some("ada")).as_deref(), Some("/u/ada"));
        assert_eq!(destination("rmhark", "", None), None);
        assert_eq!(game_of("/games/altair/updates"), Some("altair"));
        assert_eq!(game_of("/games/altair"), None);
    }
}
