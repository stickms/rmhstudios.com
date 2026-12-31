//! What `rmh-status` and `rmh-assets` share: the twin of go-services/pkg/{config,log,httpx}, Go's clock layouts and
//! an outgoing HTTP client that can say where a request spent its time.

pub mod client;
pub mod env;
pub mod gotime;
pub mod log;
pub mod web;
