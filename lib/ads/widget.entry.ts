import { mountAds } from './widget';

mountAds(document);
// Another page took this one's place in the same document (web-rs/crates/client/pages.js).
document.addEventListener('rmh:page', () => mountAds(document));
