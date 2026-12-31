use kit::data::{List, Map, Text};
use kit::table;

use super::tables::Template;

pub static POOL: List<Template> = table!("pool");
pub static WORDS: Map<List<Text>> = table!("words");
