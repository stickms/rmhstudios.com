//! Names that are kept and sent as words.

/// An enum whose values are words. Unlike `kit::names` it lists them, and reads one back.
#[macro_export]
macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $one:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        pub enum $name { $($(#[$about])* #[serde(rename = $word)] $one),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$one),+];
            pub const fn word(self) -> &'static str {
                match self { $(Self::$one => $word),+ }
            }
            pub fn read(word: &str) -> Option<Self> {
                match word { $($word => Some(Self::$one),)+ _ => None }
            }
        }
    };
}
