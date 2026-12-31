//! `/rmhtube` (`components/rmhtube/RmhTubeLanding.tsx`).

use kit::{Html, act, html, use_t};

use super::dates::since;
use super::icons::icon;
use super::panels::{hosts, upcoming, watching};
use super::parts::header;
use super::{Msg, Stage, Status};

pub fn view(app: &Stage) -> Html {
    let t = use_t("c-rmhtube");
    let own = &app.own;
    let off = app.status != Status::Connected;
    let open: Vec<_> = own
        .room_history
        .iter()
        .filter_map(|e| Some((e, app.history.iter().find(|s| s.room_id == e.room_id)?)))
        .filter(|(_, status)| status.is_open)
        .take(10)
        .collect();
    let primary = "rounded-app-sm font-semibold text-app-accent-fg transition-colors disabled:opacity-50 disabled:cursor-not-allowed bg-app-accent hover:bg-app-accent-hover";
    let listed = "flex items-center justify-between p-3 rounded-app-sm cursor-pointer transition-colors border border-app-border bg-app-bg hover:bg-app-surface-hover";
    html! {
        div class="app-page" {
            div class="border-b border-app-border" { (header(t.s("apps", "Apps"), "/apps", app.status)) }
            div class="flex-1 p-4 md:p-8" {
                div class="max-w-4xl mx-auto space-y-8" {
                    div class="text-center py-8" {
                        div class="inline-flex items-center gap-3 mb-2" {
                            (icon("monitor-play", "h-8 w-8 text-app-accent"))
                            h2 class="wash-ul text-3xl font-bold" style="font-family:var(--app-font-display)" { (t.s("watch-together", "Watch Together")) }
                        }
                        p class="text-sm text-app-text-muted" { (t.s("hero-subtitle", "Create a room, share the link, and watch YouTube, Twitch, or direct videos in sync.")) }
                    }
                    div class="grid md:grid-cols-2 gap-6" {
                        div class="rounded-app app-glass p-6" {
                            h2 class="text-xl font-semibold mb-4" { (t.s("create-room", "Create Room")) }
                            button data-do=(act(&Msg::Create)) disabled[off] class={ "w-full py-3 " (primary) } { (t.s("create-room", "Create Room")) }
                            button type="button" data-do=(act(&Msg::OpenSchedule))
                                class="mt-2 w-full py-3 rounded-app-sm font-semibold text-app-text transition-colors border border-app-border hover:bg-app-surface-hover" {
                                (use_t("watch-parties").s("schedule-party", "Schedule a party"))
                            }
                        }
                        div class="rounded-app app-glass p-6" {
                            h2 class="text-xl font-semibold mb-4" { (t.s("join-room", "Join Room")) }
                            form data-submit=(act(&Msg::SubmitJoin)) class="flex gap-2" {
                                input aria-label=(t.s("field-room-code", "Room code")) id="joinCode" name="joinCode" type="text" maxlength="6"
                                    value=(app.code) data-input=(act(&Msg::Code("$value".into()))) placeholder="ABCDEF"
                                    class="w-10 min-w-0 flex-1 px-4 py-3 rounded-app-sm font-mono text-lg uppercase tracking-widest text-center border border-app-border bg-app-bg text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                                button type="submit" disabled[off || app.code.trim().len() != 6] class={ "px-6 py-3 " (primary) } { (t.s("join", "Join")) }
                            }
                        }
                    }
                    (upcoming(app))
                    (hosts(app))
                    (watching(app))
                    @if !own.favorite_rooms.is_empty() {
                        div class="rounded-app app-glass p-6" {
                            div class="flex items-center gap-2 mb-4" {
                                (icon("star", "h-5 w-5 text-app-warning"))
                                h2 class="text-xl font-semibold" { (t.s("favorites", "Favorites")) }
                            }
                            div class="flex flex-wrap gap-2" {
                                @for id in &own.favorite_rooms {
                                    @let name = own.room_history.iter().find(|r| r.room_id == *id).and_then(|r| r.room_name.as_deref());
                                    button data-key=(id) data-do=(act(&Msg::Join(id.clone())))
                                        class="flex items-center gap-2 px-3 py-2 rounded-app-sm border border-app-border bg-app-bg hover:bg-app-surface-hover transition-colors" {
                                        span class="font-mono font-bold text-sm" { (id) }
                                        @if let Some(name) = name.filter(|n| !n.is_empty()) { span class="text-xs text-app-text-muted" { (name) } }
                                        span role="button" data-do=(act(&Msg::Favorite(id.clone()))) class="text-app-warning hover:text-app-warning"
                                            title=(t.s("remove-from-favorites", "Remove from favorites")) {
                                            (icon("star-off", "h-3.5 w-3.5"))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div class="rounded-app app-glass p-6" {
                        div class="flex items-center justify-between mb-4" {
                            h2 class="text-xl font-semibold" { (t.s("public-rooms", "Public Rooms")) }
                            button data-do=(act(&Msg::Browse))
                                class="text-sm px-3 py-1 rounded-app-sm transition-colors bg-app-surface-hover text-app-text-muted hover:text-app-text" {
                                (t.s("refresh", "Refresh"))
                            }
                        }
                        @if app.rooms.is_empty() {
                            p class="text-sm text-center py-4 text-app-text-muted" { (t.s("no-public-rooms", "No public rooms available. Create one!")) }
                        } @else {
                            div class="space-y-2" {
                                @for room in &app.rooms {
                                    div data-key=(room.room_id) class=(listed) data-do=(act(&Msg::Pick(room.room_id.clone()))) {
                                        div class="flex items-center gap-2" {
                                            span class="font-mono font-bold" { (room.room_id) }
                                            @if room.has_password { (icon("lock", "h-3.5 w-3.5 text-app-text-dim")) }
                                            span class="text-sm text-app-text-muted" { (t.with("host-name", "Host: {{name}}", &[("name", &room.host_name)])) }
                                            @if let Some(video) = room.current_video.as_deref().filter(|v| !v.is_empty()) {
                                                span class="text-xs text-app-accent truncate max-w-48" { "· " (video) }
                                            }
                                            @if room.scheduled_for.is_some_and(|at| at > app.clock) {
                                                span class="text-xs text-app-info flex items-center gap-0.5" {
                                                    (icon("clock", "h-3 w-3")) (t.s("scheduled", "Scheduled"))
                                                }
                                            }
                                        }
                                        div class="text-sm text-app-text-muted whitespace-nowrap flex items-center gap-1" {
                                            (icon("users", "h-3.5 w-3.5"))
                                            (room.member_count) "/" (room.max_members)
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @if !open.is_empty() {
                        div class="rounded-app app-glass p-6" {
                            div class="flex items-center gap-2 mb-4" {
                                (icon("history", "h-5 w-5 text-app-info"))
                                h2 class="text-xl font-semibold" { (t.s("recent-rooms", "Recent Rooms")) }
                            }
                            div class="space-y-2" {
                                @for (entry, status) in open {
                                    @let favorite = own.favorite_rooms.contains(&entry.room_id);
                                    @let title = if favorite { t.s("remove-from-favorites", "Remove from favorites") } else { t.s("add-to-favorites", "Add to favorites") };
                                    div data-key=(entry.room_id) class=(listed) data-do=(act(&Msg::Join(entry.room_id.clone()))) {
                                        div class="flex items-center gap-3 min-w-0" {
                                            span class="font-mono font-bold text-sm" { (entry.room_id) }
                                            span class="text-sm text-app-text-muted truncate" {
                                                @if let Some(name) = &entry.room_name { (name) }
                                                @else { (t.with("host-name", "Host: {{name}}", &[("name", &status.host_name.as_deref().unwrap_or(&entry.host_name))])) }
                                            }
                                            @if let Some(video) = status.current_video.as_deref().filter(|v| !v.is_empty()) {
                                                span class="text-xs text-app-accent truncate max-w-48" { "· " (video) }
                                            }
                                        }
                                        div class="flex items-center gap-2 shrink-0" {
                                            span class="text-xs text-app-text-dim flex items-center gap-1" {
                                                (icon("users", "h-3 w-3")) (status.member_count) "/" (status.max_members)
                                            }
                                            span class="text-xs text-app-text-dim flex items-center gap-1" {
                                                (icon("clock", "h-3 w-3")) (since(entry.last_visited, app.clock))
                                            }
                                            span role="button" data-do=(act(&Msg::Favorite(entry.room_id.clone()))) title=(title)
                                                class={ "rounded-app-sm p-1 transition-colors " (if favorite { "text-app-warning" } else { "text-app-text-dim hover:text-app-warning" }) } {
                                                (icon("star", if favorite { "h-3.5 w-3.5 fill-current" } else { "h-3.5 w-3.5" }))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
