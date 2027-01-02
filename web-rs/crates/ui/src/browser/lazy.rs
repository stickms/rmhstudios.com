//! Parts of the browser's code that are fetched when they are first wanted. Everything only they use is cut out of the
//! main file into one of its own (`scripts/web-rs/client.mjs`), so what is here must be reached through here alone:
//! one direct call from elsewhere puts it back in the main file, and so does an entry here that nothing calls.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use std::pin::Pin;
use std::rc::Rc;

use wasm_bindgen::JsValue;
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::Element;

use crate::islands::dialog::{Dialog, Look};

use super::dom::Listener;
use crate::islands::dialogs;

pub(super) type Answer<T> = Pin<Box<dyn Future<Output = T>>>;
pub(super) type Loaded<T> = Result<T, SplitLoaderError>;

/// The admin desk: what its buttons and forms send, its queues, tables and index.
#[wasm_split(admin, fallible)]
pub fn admin() -> Loaded<()> {
    super::admin::attach();
    super::admin_people::attach();
    super::admin_lookup::attach();
    super::admin_bots::attach();
    Ok(())
}

/// The forms of /join and /join/:code.
#[wasm_split(join, fallible)]
pub fn join() -> Loaded<()> {
    super::join::attach();
    Ok(())
}

/// The viewer of /library/albums/:albumId.
#[wasm_split(album, fallible)]
pub fn album() -> Loaded<()> {
    super::album::attach();
    Ok(())
}

/// The book reader of /library/:slug.
#[wasm_split(reader, fallible)]
pub fn reader() -> Loaded<()> {
    super::reader::attach();
    Ok(())
}

/// The home feed's composer.
#[wasm_split(compose, fallible)]
pub fn composer_row() -> Loaded<()> {
    super::compose::attach_row();
    Ok(())
}

/// "New post", as `rmh:compose` asks for it.
#[wasm_split(compose, fallible)]
pub fn compose_dialog(detail: JsValue) -> Loaded<()> {
    super::compose::dialog::open(&detail);
    Ok(())
}

/// The emoji picker, drawn into `host`.
#[wasm_split(emoji, fallible)]
pub fn emoji(host: Element, pick: Rc<dyn Fn(String)>) -> Loaded<Vec<Listener>> {
    Ok(super::emoji::mount(host, pick))
}

/// A community's wiki, read-along and invite.
#[wasm_split(handbook, fallible)]
pub fn handbook() -> Loaded<()> {
    super::handbook::attach();
    Ok(())
}

/// The fight bill of /tournaments/:id.
#[wasm_split(tournament, fallible)]
pub fn tournament() -> Loaded<()> {
    super::tournament::attach();
    Ok(())
}

/// The bug report form of /security.
#[wasm_split(security, fallible)]
pub fn security() -> Loaded<()> {
    super::security::attach();
    Ok(())
}

/// The drawer, clock, rewards and party of /arcade.
#[wasm_split(arcade, fallible)]
pub fn arcade() -> Loaded<()> {
    super::arcade::attach();
    Ok(())
}

/// The reading tools of a Log.
#[wasm_split(blog, fallible)]
pub fn blog() -> Loaded<()> {
    super::blog::attach();
    Ok(())
}

/// The market, the inventory, trade offers and the marketplace.
#[wasm_split(cards, fallible)]
pub fn cards() -> Loaded<()> {
    super::cards::attach();
    Ok(())
}

/// The presses of /wallet and /progress.
#[wasm_split(ledger, fallible)]
pub fn ledger() -> Loaded<()> {
    super::ledger::attach();
    Ok(())
}

/// RMH Elections' own frame and its live count.
#[wasm_split(elections, fallible)]
pub fn elections() -> Loaded<()> {
    super::elections::attach();
    Ok(())
}

/// The advent wall, the exchanges and a shared trade.
#[wasm_split(gifting, fallible)]
pub fn gifting() -> Loaded<()> {
    super::gifting::attach();
    Ok(())
}

/// The emoji and prompt packs.
#[wasm_split(packs, fallible)]
pub fn packs() -> Loaded<()> {
    super::packs::attach();
    Ok(())
}

/// The notifications tape of /messages.
#[wasm_split(notices, fallible)]
pub fn notices() -> Loaded<()> {
    super::notices::attach();
    Ok(())
}

/// The request board of /roadmap.
#[wasm_split(roadmap, fallible)]
pub fn roadmap() -> Loaded<()> {
    super::roadmap::attach();
    Ok(())
}

/// The sorting cabinet of /messages.
#[wasm_split(requests_desk, fallible)]
pub fn requests_desk() -> Loaded<()> {
    super::requests_desk::attach();
    Ok(())
}

#[wasm_split(talk, fallible)]
pub fn talk() -> Loaded<()> {
    super::talk::attach();
    Ok(())
}

/// The conversation's two pickers, each fetched when first opened.
#[wasm_split(talk_emoji, fallible)]
pub fn talk_emoji(
    menu: super::compose::popover::Popover,
    host: web_sys::Element,
    pick: std::rc::Rc<dyn Fn(String)>,
) -> Loaded<()> {
    let listeners = super::emoji::mount(host, pick);
    menu.listen(listeners);
    Ok(())
}

/// A conversation or a group, as the addresses of what both have name it (`/api/chats/$kind/$id`).
#[derive(Clone)]
pub struct Chat {
    pub group: bool,
    pub id: String,
}

impl Chat {
    pub fn kind(&self) -> &'static str {
        if self.group { "group" } else { "dm" }
    }

    pub fn path(&self, rest: &str) -> String {
        ["/api/chats/", self.kind(), "/", &crate::address::segment(&self.id), rest].concat()
    }
}

/// The dialogs a conversation opens.
pub enum Sheet {
    /// `many`: passed on so often that it goes to one chat at a time.
    Forward {
        message: String,
        many: bool,
    },
    Options,
    Poll,
    Checklist,
    /// The saved replies, or a new one starting from these words.
    Replies(Option<String>),
    Scheduled {
        id: String,
        content: String,
        at: String,
    },
    /// The addresses and descriptions of a message's pictures.
    Alts {
        message: String,
        pictures: Vec<(String, String)>,
    },
    /// The replies beside a group's message.
    Thread {
        message: String,
    },
}

#[wasm_split(talk_sheets, fallible)]
pub fn talk_sheets(sheet: Sheet, chat: Chat, done: std::rc::Rc<dyn Fn()>) -> Loaded<()> {
    super::talk_sheets::open(sheet, chat, done);
    Ok(())
}

/// A group's members, roles, invites and settings.
#[wasm_split(talk_group, fallible)]
pub fn talk_group(id: String, changed: std::rc::Rc<dyn Fn()>) -> Loaded<()> {
    super::talk_group::open(id, changed);
    Ok(())
}

#[wasm_split(talk_gif, fallible)]
pub fn talk_gif(
    menu: super::compose::popover::Popover,
    anchor: web_sys::Element,
    chosen: Box<dyn Fn(String, String)>,
) -> Loaded<()> {
    super::compose::gif::pick_gif(&menu, &anchor, crate::calc::placement::Side::Top, chosen);
    Ok(())
}

#[wasm_split(messages, fallible)]
pub fn messages() -> Loaded<()> {
    super::messages::attach();
    Ok(())
}

/// The slate of /create, the audience of /analytics, the casting sheet and the box office.
#[wasm_split(create, fallible)]
pub fn create() -> Loaded<()> {
    super::create::attach();
    super::studio::attach();
    Ok(())
}

/// The studio's back rooms: a build managed or written, and /drafts.
#[wasm_split(office, fallible)]
pub fn office() -> Loaded<()> {
    super::office::attach();
    Ok(())
}

/// /compete, /wager/:id and /jams.
#[wasm_split(arena, fallible)]
pub fn arena() -> Loaded<()> {
    super::arena::attach();
    Ok(())
}

/// /im/join, an invite, and /controller/:code.
#[wasm_split(dh_rooms, fallible)]
pub fn dh_rooms() -> Loaded<()> {
    super::dh_rooms::attach();
    Ok(())
}

/// The boards of /lights-out.
#[wasm_split(lights_out, fallible)]
pub fn lights_out() -> Loaded<()> {
    super::lights_out::attach();
    Ok(())
}

/// The board of /canvas.
#[wasm_split(canvas, fallible)]
pub fn canvas() -> Loaded<()> {
    super::canvas::attach();
    Ok(())
}

/// The planner of /marathon.
#[wasm_split(marathon, fallible)]
pub fn marathon() -> Loaded<()> {
    super::marathon::attach();
    Ok(())
}

/// The clue and board of /hunt.
#[wasm_split(hunt, fallible)]
pub fn hunt() -> Loaded<()> {
    super::hunt::attach();
    Ok(())
}

/// The departures board of /predictions.
#[wasm_split(predictions, fallible)]
pub fn predictions() -> Loaded<()> {
    super::predictions::attach();
    Ok(())
}

/// Plinko, on /predictions.
#[wasm_split(casino_plinko, fallible)]
pub fn casino_plinko() -> Loaded<()> {
    super::casino::plinko::attach();
    Ok(())
}

/// Blackjack, on /predictions.
#[wasm_split(casino_blackjack, fallible)]
pub fn casino_blackjack() -> Loaded<()> {
    super::casino::blackjack::attach();
    Ok(())
}

/// Hold'em, on /predictions.
#[wasm_split(casino_holdem, fallible)]
pub fn casino_holdem() -> Loaded<()> {
    super::casino::holdem::attach();
    Ok(())
}

/// Baccarat, on /predictions.
#[wasm_split(casino_baccarat, fallible)]
pub fn casino_baccarat() -> Loaded<()> {
    super::casino::baccarat::attach();
    Ok(())
}

/// Roulette, on /predictions.
#[wasm_split(casino_roulette, fallible)]
pub fn casino_roulette() -> Loaded<()> {
    super::casino::roulette::attach();
    Ok(())
}

/// A visitor's open tables, on /predictions.
#[wasm_split(casino_watch, fallible)]
pub fn casino_watch() -> Loaded<()> {
    super::casino::watch::attach();
    Ok(())
}

/// The week, the polls and the office hours.
#[wasm_split(time, fallible)]
pub fn time() -> Loaded<()> {
    super::time::attach();
    Ok(())
}

/// A deck's page and its editor.
#[wasm_split(deck, fallible)]
pub fn deck() -> Loaded<()> {
    super::deck::attach();
    Ok(())
}

/// The piles, the ranking and the year of /study.
#[wasm_split(study, fallible)]
pub fn study() -> Loaded<()> {
    super::study::attach();
    Ok(())
}

/// The vending machine of /store.
#[wasm_split(store, fallible)]
pub fn store() -> Loaded<()> {
    super::store::attach();
    Ok(())
}

/// What works on the posts of a page.
#[wasm_split(posts, fallible)]
pub fn posts() -> Loaded<()> {
    super::post::attach();
    super::feed_rows::attach();
    Ok(())
}

/// /rings: starting, joining, leaving and closing a webring.
#[wasm_split(rings, fallible)]
pub fn rings() -> Loaded<()> {
    super::rings::attach();
    Ok(())
}

/// /series: starting one, following, and the author's tools.
#[wasm_split(series, fallible)]
pub fn series() -> Loaded<()> {
    super::series::attach();
    Ok(())
}

/// /saves: folders, notes and reminders.
#[wasm_split(saves, fallible)]
pub fn saves() -> Loaded<()> {
    super::saves::attach();
    Ok(())
}

/// /feeds, /feeds/$id and /lists/$id.
#[wasm_split(feeds, fallible)]
pub fn feeds() -> Loaded<()> {
    super::feeds::attach();
    Ok(())
}

/// The Connections pages: the board and the form.
#[wasm_split(connections, fallible)]
pub fn connections() -> Loaded<()> {
    super::connections::attach();
    Ok(())
}

/// /spaces/$id: the room's hub and voice.
#[wasm_split(spaces, fallible)]
pub fn spaces() -> Loaded<()> {
    super::spaces::attach();
    Ok(())
}

/// /follows: its search, rows and bulk bar.
#[wasm_split(follows, fallible)]
pub fn follows() -> Loaded<()> {
    super::follows::attach();
    Ok(())
}

/// A profile: its acts, its menu and dialogs, what arrives after it.
#[wasm_split(profile, fallible)]
pub fn profile() -> Loaded<()> {
    super::profile::attach();
    Ok(())
}

/// The profile's editor, which its owner alone opens.
#[wasm_split(profile_edit, fallible)]
pub fn profile_edit(person: super::profile::Person) -> Loaded<()> {
    super::profile_edit::open(person);
    Ok(())
}

/// The showcase's editor, in the same part.
#[wasm_split(profile_edit, fallible)]
pub fn showcase_edit(person: super::profile::Person) -> Loaded<()> {
    super::profile_showcase::open(person);
    Ok(())
}

#[wasm_split(calls, fallible)]
pub fn call(person: super::call::Person) -> Loaded<Answer<()>> {
    Ok(Box::pin(super::call::start(person, None)))
}

#[wasm_split(calls, fallible)]
pub fn group_call(user: String) -> Loaded<()> {
    super::call::group_with(user);
    Ok(())
}

/// A post's poll, code snippet, vibe and trade card.
#[wasm_split(post_extras, fallible)]
pub fn post_extras() -> Loaded<()> {
    super::post_extras::attach();
    Ok(())
}

/// One post's page: its replies, the reply fields, what is fetched after it.
#[wasm_split(post_page, fallible)]
pub fn post_page() -> Loaded<()> {
    super::post_page::attach();
    Ok(())
}

/// Home's feed: the next pages, the other tab, what arrives by itself.
#[wasm_split(home, fallible)]
pub fn home() -> Loaded<()> {
    super::home::attach();
    Ok(())
}

/// Explore's search as it is typed, its saved searches, and a tag's next page.
#[wasm_split(explore, fallible)]
pub fn explore() -> Loaded<()> {
    super::explore::attach();
    Ok(())
}

/// `~`: Explore over the page being read.
#[wasm_split(explore_modal, fallible)]
pub fn explore_modal() -> Loaded<()> {
    super::explore_modal::open();
    Ok(())
}

/// The right-hand column's numbers and lists.
#[wasm_split(margin, fallible)]
pub fn margin() -> Loaded<()> {
    super::margin::attach();
    Ok(())
}

/// How fast the page was for its reader. The browser keeps what happened before this arrives.
#[wasm_split(rum, fallible)]
pub fn rum() -> Loaded<()> {
    super::rum::attach();
    Ok(())
}

/// The controls of a news article and of the stories.
#[wasm_split(reading, fallible)]
pub fn reading() -> Loaded<()> {
    super::reading::attach();
    Ok(())
}

/// A community's other tabs, and the directory's events and spaces.
#[wasm_split(community_tabs, fallible)]
pub fn community_tabs() -> Loaded<()> {
    super::community_tabs::attach();
    Ok(())
}

/// The reading tools of a news article written for the site.
#[wasm_split(story, fallible)]
pub fn story() -> Loaded<()> {
    super::story::attach();
    Ok(())
}

/// The communities directory's search and dialogs.
#[wasm_split(communities, fallible)]
pub fn communities() -> Loaded<()> {
    super::communities::attach();
    // The library's catalogue rides here: a part of its own made the splitter move 7 KB of shared code into the main file.
    super::library::attach();
    Ok(())
}

/// The hub, discussions, profiles, the points shop and the membership plans.
#[wasm_split(community_pages, fallible)]
pub fn community_pages() -> Loaded<()> {
    super::community_pages::attach();
    Ok(())
}

/// The games library's search, filters, folds and favourites.
#[wasm_split(games, fallible)]
pub fn games() -> Loaded<()> {
    super::games::attach();
    Ok(())
}

/// The games' own frame: its drawer, and the buttons of the shop, market, trades and updates.
#[wasm_split(steam, fallible)]
pub fn steam() -> Loaded<()> {
    super::steam::attach();
    Ok(())
}

/// What is done on a title's pages under /games.
#[wasm_split(titles, fallible)]
pub fn titles() -> Loaded<()> {
    super::titles::attach();
    Ok(())
}

/// The games Store's shelves, screenshots, follow button and reviews.
#[wasm_split(games_store, fallible)]
pub fn games_store() -> Loaded<()> {
    super::games_store::attach();
    Ok(())
}

/// The toolbox's filter and pins.
#[wasm_split(tools, fallible)]
pub fn tools() -> Loaded<()> {
    super::tools::attach();
    Ok(())
}

/// The money and number calculators.
#[wasm_split(tool_money, fallible)]
pub fn tool_money() -> Loaded<()> {
    super::toolbox::money::attach();
    Ok(())
}

/// The date and clock tools.
#[wasm_split(tool_time, fallible)]
pub fn tool_time() -> Loaded<()> {
    super::toolbox::time::attach();
    Ok(())
}

/// Dice, coins and names drawn.
#[wasm_split(tool_chance, fallible)]
pub fn tool_chance() -> Loaded<()> {
    super::toolbox::chance::attach();
    Ok(())
}

/// The text tools.
#[wasm_split(tool_text, fallible)]
pub fn tool_text() -> Loaded<()> {
    super::toolbox::text::attach();
    Ok(())
}

/// The keys, recipes and badges of /developer.
#[wasm_split(developer_keys, fallible)]
pub fn developer_keys() -> Loaded<()> {
    super::developer::attach();
    Ok(())
}

/// The webhook console.
#[wasm_split(developer_webhooks, fallible)]
pub fn developer_webhooks() -> Loaded<()> {
    super::developer_webhooks::attach();
    Ok(())
}

/// The API explorer's filter, form, sending and code.
#[wasm_split(developer_explorer, fallible)]
pub fn developer_explorer() -> Loaded<()> {
    super::developer_explorer::attach();
    Ok(())
}

/// The developer's converters.
#[wasm_split(tool_dev, fallible)]
pub fn tool_dev() -> Loaded<()> {
    super::toolbox::dev::attach();
    Ok(())
}

/// Health, home, paper and recipe.
#[wasm_split(tool_sums, fallible)]
pub fn tool_sums() -> Loaded<()> {
    super::toolbox::sums::attach();
    Ok(())
}

/// The cleaner, the counters, codes and typing.
#[wasm_split(tool_words, fallible)]
pub fn tool_words() -> Loaded<()> {
    super::toolbox::words::attach();
    Ok(())
}

/// Tokens, JSON, User-Agent and one-time codes.
#[wasm_split(tool_data, fallible)]
pub fn tool_data() -> Loaded<()> {
    super::toolbox::data::attach();
    Ok(())
}

/// JSON, CSV, data, Markdown, SQL and code.
#[wasm_split(tool_format, fallible)]
pub fn tool_format() -> Loaded<()> {
    super::toolbox::format::attach();
    Ok(())
}

/// Hashes, passwords, data addresses and QR codes.
#[wasm_split(tool_secrets, fallible)]
pub fn tool_secrets() -> Loaded<()> {
    super::toolbox::secrets::attach();
    Ok(())
}

/// Schedules, time zones, locales and the calculator.
#[wasm_split(tool_clock, fallible)]
pub fn tool_clock() -> Loaded<()> {
    super::toolbox::clock::attach();
    Ok(())
}

/// Regular expressions and colour vision.
#[wasm_split(tool_inspect, fallible)]
pub fn tool_inspect() -> Loaded<()> {
    super::toolbox::inspect::attach();
    Ok(())
}

/// Pictures, sound and video cut, packed and turned into other kinds.
#[wasm_split(tool_pictures, fallible)]
pub fn tool_pictures() -> Loaded<()> {
    super::toolbox::pictures::attach();
    Ok(())
}

/// Bingo sets and cards.
#[wasm_split(tool_bingo, fallible)]
pub fn tool_bingo() -> Loaded<()> {
    super::toolbox::bingo::attach();
    Ok(())
}

/// What a file says about itself.
#[wasm_split(tool_metadata, fallible)]
pub fn tool_metadata() -> Loaded<()> {
    super::toolbox::metadata::attach();
    Ok(())
}

/// Words read out of pictures.
#[wasm_split(tool_ocr, fallible)]
pub fn tool_ocr() -> Loaded<()> {
    super::toolbox::ocr::attach();
    Ok(())
}

/// Media fetched from a post.
#[wasm_split(tool_downloader, fallible)]
pub fn tool_downloader() -> Loaded<()> {
    super::toolbox::downloader::attach();
    Ok(())
}

/// The PDF editor.
#[wasm_split(tool_pdf, fallible)]
pub fn tool_pdf() -> Loaded<()> {
    super::toolbox::pdf::attach();
    Ok(())
}

/// Colours and CSS.
#[wasm_split(tool_colour, fallible)]
pub fn tool_colour() -> Loaded<()> {
    super::toolbox::colour::attach();
    Ok(())
}

/// /settings/device: what this browser keeps, and clearing it.
#[wasm_split(device, fallible)]
pub fn device() -> Loaded<()> {
    super::settings_device::attach();
    Ok(())
}

/// /share: what was shared, into the composer.
#[wasm_split(share, fallible)]
pub fn share() -> Loaded<()> {
    super::share::attach();
    Ok(())
}

/// A persona's chat.
#[wasm_split(persona, fallible)]
pub fn persona() -> Loaded<()> {
    super::persona::attach();
    Ok(())
}

/// /settings/profile: what is worn, the links, the tabs about a member and their birthday.
#[wasm_split(profile_settings, fallible)]
pub fn profile_settings() -> Loaded<()> {
    super::profile_settings::attach();
    Ok(())
}

/// The credits' search and filters.
#[wasm_split(credits, fallible)]
pub fn credits() -> Loaded<()> {
    super::credits::attach();
    Ok(())
}

/// The site history's filter, views and frames.
#[wasm_split(site_history, fallible)]
pub fn site_history() -> Loaded<()> {
    super::site_history::attach();
    Ok(())
}

/// The history's filters and removals.
#[wasm_split(history, fallible)]
pub fn history() -> Loaded<()> {
    super::history::attach();
    Ok(())
}

/// The drawer of ventures, turned by key, wheel, touch and tab.
#[wasm_split(drawer, fallible)]
pub fn drawer() -> Loaded<()> {
    super::drawer::attach();
    Ok(())
}

/// The page a link to another site passes through.
#[wasm_split(out, fallible)]
pub fn out() -> Loaded<()> {
    super::out::attach();
    Ok(())
}

/// What the shell lays over a page.
#[wasm_split(overlays, fallible)]
pub fn overlays() -> Loaded<()> {
    super::overlays::attach();
    Ok(())
}

/// The command palette, opened or shut.
#[wasm_split(palette, fallible)]
pub fn palette() -> Loaded<()> {
    super::palette::toggle();
    Ok(())
}

/// The lists of the settings pages.
#[wasm_split(keys_editor, fallible)]
pub fn keys_editor() -> Loaded<()> {
    super::keys_editor::attach();
    Ok(())
}

#[wasm_split(arrange, fallible)]
pub fn arrange() -> Loaded<()> {
    super::arrange::attach();
    Ok(())
}

#[wasm_split(desk, fallible)]
pub fn desk() -> Loaded<()> {
    super::desk::attach();
    super::privacy::attach();
    Ok(())
}

/// The theme studio.
#[wasm_split(theme_studio, fallible)]
pub fn theme_studio() -> Loaded<()> {
    super::theme_studio::attach();
    Ok(())
}

/// A build's page and its issues.
#[wasm_split(builds, fallible)]
pub fn builds() -> Loaded<()> {
    super::builds::attach();
    Ok(())
}

/// The settings pages: the desk's search and their controls.
#[wasm_split(settings, fallible)]
pub fn settings() -> Loaded<()> {
    super::settings::attach();
    Ok(())
}

/// What a member's device and account settle between them.
#[wasm_split(appearance, fallible)]
pub fn appearance() -> Loaded<Answer<()>> {
    Ok(Box::pin(async {
        super::referral::claim().await;
        super::appearance::refresh_theme().await;
        super::appearance::pull().await;
    }))
}

#[wasm_split(dialogs, fallible)]
pub fn confirm(question: dialogs::Confirm) -> Loaded<Answer<bool>> {
    Ok(Box::pin(dialogs::confirm(question)))
}

#[wasm_split(dialogs, fallible)]
pub fn prompt(question: dialogs::Prompt) -> Loaded<Answer<Option<String>>> {
    Ok(Box::pin(dialogs::prompt(question)))
}

/// The report dialog, for a member's words that are not a post.
#[wasm_split(dialogs, fallible)]
pub fn report(entity: &'static str, id: String) -> Loaded<()> {
    super::post_menu::report_text(entity, id);
    Ok(())
}

/// The report sheet a shaken phone opens.
#[wasm_split(dialogs, fallible)]
pub fn feedback() -> Loaded<()> {
    super::feedback::open();
    Ok(())
}

/// Voice calls: the hub's socket, the banner and the frame that keeps a call through page changes.
#[wasm_split(calls, fallible)]
pub fn calls() -> Loaded<()> {
    super::call::attach();
    Ok(())
}

/// For another part that draws its own dialog.
#[wasm_split(dialogs, fallible)]
pub fn dialog(look: Look, html: String, dismissed: Box<dyn Fn()>) -> Loaded<Option<Dialog>> {
    Ok(Dialog::open(look, &html, dismissed))
}

pub type Heard = Box<dyn FnMut(&Element, web_sys::Event)>;

#[wasm_split(dialogs, fallible)]
pub fn dialog_on(dialog: Dialog, event: &'static str, run: Heard) -> Loaded<()> {
    dialog.on(event, run);
    Ok(())
}

#[wasm_split(dialogs, fallible)]
pub fn dialog_close(dialog: Dialog) -> Loaded<()> {
    dialog.close();
    Ok(())
}

#[wasm_split(dialogs, fallible)]
pub fn unsent_work(lines: Vec<String>) -> Loaded<Answer<Option<bool>>> {
    Ok(Box::pin(dialogs::unsent_work(lines)))
}

/// The picture viewer, opened at a pressed tile. With none, it is only fetched.
#[wasm_split(viewer, fallible)]
pub fn viewer(tile: Option<web_sys::Element>) -> Loaded<()> {
    if let Some(tile) = tile {
        super::viewer::open(tile);
    }
    Ok(())
}

/// What else of a post stands in the menu's part.
pub enum PostAsk {
    /// The dialog "edited" opens.
    History(String),
    /// The reactions to start a card's with, at a point of the window.
    React(web_sys::Element, (i32, i32)),
    /// A site admin's dialog for a reply, or for a removed post: what, the words it says, and what follows.
    Moderate(super::post_menu::Subject, String, Box<dyn Fn(&str)>),
}

#[wasm_split(post_menu, fallible)]
pub fn post_ask(ask: PostAsk) -> Loaded<()> {
    match ask {
        PostAsk::History(id) => super::post_menu::history(id),
        PostAsk::React(card, at) => super::post_menu::reactions(card, Some(at)),
        PostAsk::Moderate(subject, words, done) => super::post_menu::moderate(subject, &words, done),
    }
    Ok(())
}

/// A post's menu. With no trigger it is only fetched.
#[wasm_split(post_menu, fallible)]
pub fn post_menu(trigger: Option<web_sys::Element>) -> Loaded<()> {
    if let Some(trigger) = trigger {
        super::post_menu::toggle(trigger);
    }
    Ok(())
}

/// What moves or is chosen on RMH Capital.
#[wasm_split(brand_capital, fallible)]
pub fn brand_capital() -> Loaded<()> {
    super::brand_capital::attach();
    Ok(())
}

/// What moves or is chosen on RMH Datacenter.
#[wasm_split(brand_datacenter, fallible)]
pub fn brand_datacenter() -> Loaded<()> {
    super::brand_datacenter::attach();
    Ok(())
}

/// What moves or is chosen on RMH PMC.
#[wasm_split(brand_pmc, fallible)]
pub fn brand_pmc() -> Loaded<()> {
    super::brand_pmc::attach();
    Ok(())
}

/// What moves or is chosen on Deeplink.
#[wasm_split(brand_deeplink, fallible)]
pub fn brand_deeplink() -> Loaded<()> {
    super::brand_deeplink::attach();
    Ok(())
}

/// What moves or is chosen on Adaptive Intelligence (RMH Tech).
#[wasm_split(brand_rmhtech, fallible)]
pub fn brand_rmhtech() -> Loaded<()> {
    super::brand_rmhtech::attach();
    Ok(())
}

/// The front desk of /help.
#[wasm_split(help, fallible)]
pub fn help() -> Loaded<()> {
    super::help::attach();
    Ok(())
}

/// The rope of /safety/pile-on.
#[wasm_split(pile_on, fallible)]
pub fn pile_on() -> Loaded<()> {
    super::pile_on::attach();
    Ok(())
}

/// The stones of /translate.
#[wasm_split(translate, fallible)]
pub fn translate() -> Loaded<()> {
    super::translate::attach();
    Ok(())
}

/// The reviewer of /study/review.
#[wasm_split(review, fallible)]
pub fn review() -> Loaded<()> {
    super::review::attach();
    Ok(())
}

/// The practice test of a deck.
#[wasm_split(practice, fallible)]
pub fn practice() -> Loaded<()> {
    super::practice::attach();
    Ok(())
}

/// A community's page for a member.
#[wasm_split(community, fallible)]
pub fn community() -> Loaded<()> {
    super::community::attach();
    Ok(())
}

/// A community's mod tools.
#[wasm_split(community_mod, fallible)]
pub fn community_mod() -> Loaded<()> {
    super::community_mod::attach();
    Ok(())
}

/// The menu a moderator has on a member, under `trigger`: "Time out…" and "Ban…", each opening its dialog.
#[wasm_split(community_mod, fallible)]
pub fn community_sanction_menu(
    trigger: Element,
    slug: String,
    member: String,
    name: String,
    done: Rc<dyn Fn(&'static str)>,
) -> Loaded<()> {
    super::community_mod::sanction::menu(&trigger, &slug, &member, &name, done);
    Ok(())
}

/// The moderators' notes about a member. `changed` hears how many there are, when read and after each change.
#[wasm_split(community_mod, fallible)]
pub fn community_notes(slug: String, member: String, name: String, changed: Box<dyn Fn(usize)>) -> Loaded<()> {
    super::community_mod::notes::open(&slug, &member, &name, changed);
    Ok(())
}

/// The controls of /settings/security.
#[wasm_split(security_desk, fallible)]
pub fn security_desk() -> Loaded<()> {
    super::security_desk::attach();
    Ok(())
}

/// The presses of the Deadlock tracker's pages.
#[wasm_split(deadlock, fallible)]
pub fn deadlock() -> Loaded<()> {
    super::deadlock::attach();
    Ok(())
}

/// The admin pages whose work the desk's script cannot do.
#[wasm_split(admin_ops, fallible)]
pub fn admin_ops() -> Loaded<()> {
    super::admin_ops::attach();
    Ok(())
}

/// What the admin publishing pages do besides the desk: release drafts, cap grants, album uploads and order.
#[wasm_split(admin_publish, fallible)]
pub fn admin_publish() -> Loaded<()> {
    super::admin_publish::attach();
    Ok(())
}

/// The desk a Log is written at.
#[wasm_split(admin_blog, fallible)]
pub fn admin_blog() -> Loaded<()> {
    super::admin_blog::attach();
    Ok(())
}

/// The composing table of /admin/email.
#[wasm_split(admin_email, fallible)]
pub fn admin_email() -> Loaded<()> {
    super::admin_email::attach();
    Ok(())
}

/// What a few admin pages do besides the desk's own acts.
#[wasm_split(admin_more, fallible)]
pub fn admin_more() -> Loaded<()> {
    super::admin_more::attach();
    Ok(())
}

/// An admin's controls over the books of /library.
#[wasm_split(library_admin, fallible)]
pub fn library_admin() -> Loaded<()> {
    super::library_admin::attach();
    Ok(())
}

/// The dialog that adds books to /library.
#[wasm_split(library_upload, fallible)]
pub fn library_upload() -> Loaded<()> {
    super::library_upload::open();
    Ok(())
}

/// My reading, /library's sixth drawer.
#[wasm_split(library_reading, fallible)]
pub fn library_reading() -> Loaded<()> {
    super::library_reading::attach();
    Ok(())
}

/// The stage door: signing in and what is round it.
#[wasm_split(door, fallible)]
pub fn door() -> Loaded<()> {
    super::door::attach();
    Ok(())
}

/// RMH Research's pages.
#[wasm_split(research, fallible)]
pub fn research() -> Loaded<()> {
    super::research::attach();
    Ok(())
}

/// The scroll reveal of /design.
#[wasm_split(design, fallible)]
pub fn design() -> Loaded<()> {
    super::design::attach();
    Ok(())
}

/// The referral storage write and redirect of /ref/:code.
#[wasm_split(ref_code, fallible)]
pub fn ref_code() -> Loaded<()> {
    super::ref_code::attach();
    Ok(())
}
