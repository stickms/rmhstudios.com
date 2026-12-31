use kit::data::{List, Text};
use kit::table;

use super::tables::{Item, Template};

pub static POOL: List<List<Template>> = table!("pool");
