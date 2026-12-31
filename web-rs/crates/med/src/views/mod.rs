//! A module for each page. Each says whether it is drawn yet (`READY`: until then the page is React's), what it asks the
//! site's API (`asks`; `member_asks` for what only a signed-in reader is asked), and what its head says (`head`).

pub mod ask;
pub mod build;
pub mod index;
pub mod lists;
pub mod live;
pub mod practice;
pub mod rail;
pub mod school;
pub mod stats;
pub mod tracker;
