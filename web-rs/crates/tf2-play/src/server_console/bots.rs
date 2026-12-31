//! `tf_bot_add`, `tf_bot_kick` and `tf_bot_kill`.

use source_console::server;
use source_server::host::Tf2MatchHost;
use source_sim::constants::*;
use source_sim::game::player;
use source_sim::game::world::World;

use super::{SUCCESS, ServerConsole, WARN, class_index, plural, say};

impl ServerConsole {
    fn set_quota(&mut self, count: usize) {
        self.values.insert("tf_bot_quota", count.to_string());
    }

    pub(super) fn bot_add(&mut self, host: &mut Tf2MatchHost, me: i32, words: &[String]) {
        let tell = |w: &mut World, text: &str, level: i32| say(w, Some(me), text, level, None);
        let most = host.options.max_players;
        let req = match server::parse_bot_add(words, most) {
            Ok(req) => req,
            Err(why) => return tell(&mut host.world, &why, WARN),
        };
        let count = req.count.min(most.saturating_sub(host.player_count()));
        if count == 0 {
            return tell(&mut host.world, &format!("tf_bot_add: the server is full ({most} players)"), WARN);
        }
        // Bots of the quota raise it: it keeps them when humans come and go.
        if req.quota {
            host.options.bot_count = most.min(host.bots().len() + count);
        }
        let difficulty = req.difficulty.map_or(host.bot_difficulty, |d| d as i32);
        let mut added = 0;
        for _ in 0..count {
            if host.add_bots_to(1, req.team, difficulty) == 0 {
                break;
            }
            added += 1;
            let Some(&bot) = host.bots().last() else { break };
            if let Some(name) = &req.name
                && let Some(p) = host.world.tf_player_mut(bot)
            {
                p.name.clone_from(name);
            }
            if let Some(class) = req.class.map(class_index) {
                self.fixed_classes.insert(bot, class);
                host.world.with_rules(|w, rules| {
                    player::request_class(w, rules, bot, class);
                    // One that has spawned as another class starts over as this one.
                    if w.is_alive(bot) && w.tf_player(bot).is_some_and(|p| p.player_class != class) {
                        rules.respawn_now(w, bot, true);
                    }
                });
            }
        }
        if req.quota {
            self.set_quota(host.options.bot_count);
        }
        let class = req.class.map_or(String::new(), |c| format!(" ({c})"));
        tell(&mut host.world, &format!("Added {added} bot{}{class}", plural(added)), SUCCESS);
    }

    pub(super) fn bot_remove(&mut self, host: &mut Tf2MatchHost, me: i32, who: &str, kill: bool) {
        let who_lower = who.to_lowercase();
        let w = &host.world;
        let is_target = |b: &i32| {
            let (Some(e), Some(p)) = (w.entity(*b), w.tf_player(*b)) else { return false };
            let team = match e.team {
                TF_TEAM_RED => "red",
                TF_TEAM_BLUE => "blue",
                TEAM_SPECTATOR => "spectator",
                _ => "none",
            };
            let class = CLASS_NAMES.get(p.player_class as usize);
            who_lower == "all"
                || p.name.to_lowercase() == who_lower
                || class.is_some_and(|c| *c == who_lower)
                || team == who_lower
        };
        let targets: Vec<i32> = host.bots().into_iter().filter(is_target).collect();
        let verb = if kill { "tf_bot_kill" } else { "tf_bot_kick" };
        if targets.is_empty() {
            return say(&mut host.world, Some(me), &format!("{verb}: no bot matches \"{who}\""), WARN, None);
        }
        for &b in &targets {
            if kill {
                host.world.with_rules(|w, rules| player::commit_suicide(w, rules, b, false));
            } else {
                host.remove_bot(b);
            }
        }
        if !kill {
            host.options.bot_count = host.options.bot_count.saturating_sub(targets.len());
            self.set_quota(host.options.bot_count);
        }
        let done = if kill { "Killed" } else { "Kicked" };
        let text = format!("{done} {} bot{}", targets.len(), plural(targets.len()));
        say(&mut host.world, Some(me), &text, SUCCESS, None);
    }
}
