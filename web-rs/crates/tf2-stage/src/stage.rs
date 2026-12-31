//! What is to be seen.

use tf2_loadout::bodygroups;
use tf2_loadout::catalog::{Bodygroups, TfClass};
use tf2_loadout::models::{AnimIndex, ModelIds, Team, anim_url, model_url};
use tf2_loadout::warpaint::WarPaint;
use tf2_loadout::worn::{EffectSpec, Worn};

/// Something worn, by the address of its file.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// No other part of the player has it. One whose key and file stay is not made anew.
    pub key: String,
    pub url: String,
    /// `#rrggbb`.
    pub tint: Option<String>,
    pub paint: Option<WarPaint>,
    pub effect: Option<EffectSpec>,
    pub festive: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub body: String,
    pub class: TfClass,
    pub bodygroups: Bodygroups,
    pub parts: Vec<Part>,
    /// Around the whole player: a taunt's.
    pub effect: Option<EffectSpec>,
    /// The file of the clip it plays, over and over. None is the loadout screen's own idle.
    pub clip: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub part: Part,
    /// Who would wear it: some hats are another shape on each class.
    pub class: Option<TfClass>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Show {
    Player(Player),
    Item(Item),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub show: Show,
    pub team: Team,
    /// Radians a second it turns by itself. Never under the Still setting.
    pub turning: f32,
    /// Nobody turns it: the player is scenery, as behind the HUD editor's panels.
    pub bare: bool,
}

impl Stage {
    /// A class with what it wears. `picked` is a clip chosen from the list, `taunt` a taunt's item. None when there is no
    /// model of the class yet.
    pub fn player(
        ids: &ModelIds,
        anims: &AnimIndex,
        class: TfClass,
        worn: &[Worn],
        taunt: Option<i32>,
        picked: Option<&str>,
    ) -> Option<Self> {
        let parts = worn.iter().filter_map(|one| {
            let model = ids.pick(one.item, Some(class), one.style)?;
            Some(Part {
                key: [&one.key, ":", &model].concat(),
                url: model_url(&model),
                tint: one.tint.clone(),
                paint: one.paint.clone(),
                effect: one.effect.clone(),
                festive: one.festive,
            })
        });
        let clip = anims.playing(class, picked, taunt, worn.iter().find_map(|one| one.stance));
        Some(Self::of(Show::Player(Player {
            body: model_url(&ids.class(class)?),
            class,
            bodygroups: bodygroups::merge(worn.iter().filter_map(|one| one.bodygroups.as_ref())),
            parts: parts.collect(),
            effect: None,
            clip: clip.map(|clip| anim_url(class, &clip)),
        })))
    }

    /// One item by itself. None when it has no model.
    pub fn item(ids: &ModelIds, class: Option<TfClass>, one: &Worn) -> Option<Self> {
        let model = ids.pick(one.item, class, one.style)?;
        let part = Part {
            key: String::new(),
            url: model_url(&model),
            tint: one.tint.clone(),
            paint: one.paint.clone(),
            effect: one.effect.clone(),
            festive: one.festive,
        };
        Some(Self::of(Show::Item(Item { part, class })))
    }

    fn of(show: Show) -> Self {
        Self { show, team: Team::Red, turning: 0.0, bare: false }
    }

    pub fn team(mut self, team: Team) -> Self {
        self.team = team;
        self
    }
    /// The effect of a taunt, around the player.
    pub fn effect(mut self, effect: Option<EffectSpec>) -> Self {
        if let Show::Player(player) = &mut self.show {
            player.effect = effect;
        }
        self
    }
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }
}
