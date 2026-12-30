//! The Zustand stores of the four tables (`engine/<game>/store.ts`), as the same object with the same keys.

use serde_json::{Map, Value, json};

use super::Game;

#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    game: Game,
    pub data: Map<String, Value>,
}

const NULL: &Value = &Value::Null;

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn initial(game: Game) -> Map<String, Value> {
    let mut data = object(json!({
        "connectionStatus": "disconnected", "viewMode": "lobby", "roomList": [], "roomInfo": null, "players": [],
        "myUserId": null, "error": null,
    }));
    data.append(&mut object(match game {
        Game::Blackjack => json!({
            "tablePhase": "idle", "roundNumber": 0, "dealerHand": [], "dealerValue": null, "currentTurnUserId": null,
            "bettingCountdown": null, "turnTimeout": null, "lastRoundResults": null, "insuranceTimeout": null,
        }),
        Game::Holdem => json!({
            "phase": "waiting", "handNumber": 0, "communityCards": [], "pot": 0, "sidePots": [],
            "currentTurnUserId": null, "currentBet": 0, "minRaise": 0, "turnTimeout": null, "lastHandResults": null,
            "resultsCountdown": null,
        }),
        Game::Baccarat => json!({
            "tablePhase": "idle", "roundNumber": 0, "playerHand": [], "bankerHand": [], "bettingCountdown": null,
            "history": [], "lastResult": null,
        }),
        Game::Roulette => json!({
            "tablePhase": "idle", "roundNumber": 0, "bettingCountdown": null, "spinResult": null, "history": [],
            "lastRoundResult": null, "stagedBets": [],
        }),
    }));
    data
}

impl Store {
    pub fn new(game: Game) -> Self {
        Self { game, data: initial(game) }
    }

    pub fn get(&self, key: &str) -> &Value {
        self.data.get(key).unwrap_or(NULL)
    }

    pub fn text(&self, key: &str) -> &str {
        self.get(key).as_str().unwrap_or_default()
    }

    pub fn list(&self, key: &str) -> &[Value] {
        self.get(key).as_array().map_or(&[], Vec::as_slice)
    }

    pub fn set(&mut self, key: &str, value: impl Into<Value>) {
        self.data.insert(key.to_owned(), value.into());
    }

    fn take(&mut self, key: &str, from: &Value, their: &str) {
        self.set(key, from[their].clone());
    }

    fn all(&mut self, from: &Value, keys: &[&str]) {
        for key in keys {
            self.take(key, from, key);
        }
    }

    fn clear(&mut self, keys: &[&str]) {
        let fresh = initial(self.game);
        for key in keys {
            self.set(key, fresh.get(*key).cloned().unwrap_or_default());
        }
    }

    fn append(&mut self, key: &str, value: Value) {
        let mut list = self.list(key).to_vec();
        list.push(value);
        self.set(key, list);
    }

    /// The event `name` (without its prefix) as `bindTable` and the game's `bind` hand it to the store.
    pub fn heard(&mut self, name: &str, data: &Value) {
        use Game::{Baccarat, Blackjack, Holdem, Roulette};
        match (name, self.game) {
            ("room_list", _) => self.take("roomList", data, "rooms"),
            ("room_joined", _) => {
                self.set("roomInfo", data.clone());
                self.set("viewMode", "room");
            }
            ("room_left", game) => {
                self.set("viewMode", "lobby");
                self.clear(match game {
                    Blackjack => &[
                        "roomInfo",
                        "tablePhase",
                        "players",
                        "dealerHand",
                        "dealerValue",
                        "currentTurnUserId",
                        "bettingCountdown",
                        "turnTimeout",
                        "lastRoundResults",
                        "insuranceTimeout",
                    ],
                    Holdem => &[
                        "roomInfo",
                        "phase",
                        "players",
                        "communityCards",
                        "pot",
                        "sidePots",
                        "currentTurnUserId",
                        "lastHandResults",
                    ],
                    Baccarat => &[
                        "roomInfo",
                        "tablePhase",
                        "players",
                        "playerHand",
                        "bankerHand",
                        "bettingCountdown",
                        "lastResult",
                    ],
                    Roulette => &[
                        "roomInfo",
                        "tablePhase",
                        "players",
                        "bettingCountdown",
                        "spinResult",
                        "lastRoundResult",
                        "stagedBets",
                    ],
                });
            }
            ("room_updated", _) => {
                if let (Some(Value::Object(room)), Value::Object(change)) = (self.data.get_mut("roomInfo"), data) {
                    room.extend(change.clone());
                }
            }
            ("table_state", game) => match game {
                Blackjack => {
                    self.take("tablePhase", data, "phase");
                    self.all(
                        data,
                        &[
                            "roundNumber",
                            "players",
                            "dealerHand",
                            "dealerValue",
                            "currentTurnUserId",
                            "bettingCountdown",
                            "turnTimeout",
                        ],
                    );
                    self.set("lastRoundResults", Value::Null);
                }
                Holdem => self.all(
                    data,
                    &[
                        "phase",
                        "handNumber",
                        "players",
                        "communityCards",
                        "pot",
                        "sidePots",
                        "currentTurnUserId",
                        "currentBet",
                        "minRaise",
                        "turnTimeout",
                        "resultsCountdown",
                    ],
                ),
                Baccarat => {
                    self.take("tablePhase", data, "phase");
                    self.all(
                        data,
                        &["roundNumber", "players", "playerHand", "bankerHand", "bettingCountdown", "history"],
                    );
                }
                Roulette => {
                    self.take("tablePhase", data, "phase");
                    self.take("spinResult", data, "lastResult");
                    self.all(data, &["roundNumber", "players", "bettingCountdown", "history"]);
                }
            },
            ("player_joined", game) => {
                if self.list("players").iter().any(|p| p["userId"] == data["userId"]) {
                    return;
                }
                let mut seat = json!({
                    "userId": data["userId"], "userName": data["userName"], "avatarUrl": data["avatarUrl"],
                    "seatIndex": data["seatIndex"],
                });
                let rest = match game {
                    Blackjack => json!({
                        "hand": [], "bet": 0, "status": "waiting", "handValue": null, "result": null, "payout": 0,
                        "insuranceBet": 0, "insuranceResult": null,
                        "sessionStats": {"totalBet": 0, "totalWon": 0, "handsPlayed": 0, "handsWon": 0, "blackjacks": 0},
                        "hasSplit": false, "activeSplitIndex": -1, "splitHands": [],
                    }),
                    Holdem => json!({
                        "holeCards": null, "currentBet": 0, "totalChips": 0, "folded": false, "allIn": false,
                        "lastAction": null, "sittingOut": true, "isDealer": false, "isSmallBlind": false,
                        "isBigBlind": false,
                        "sessionStats":
                            {"totalBuyIn": 0, "totalCashOut": 0, "handsPlayed": 0, "handsWon": 0, "biggestPot": 0},
                    }),
                    Baccarat => json!({
                        "bets": {"player": 0, "banker": 0, "tie": 0, "playerPair": 0, "bankerPair": 0,
                            "playerDragon": 0, "bankerDragon": 0},
                        "totalBetThisRound": 0, "lastPayout": 0,
                        "sessionStats": {"totalBet": 0, "totalWon": 0, "roundsPlayed": 0},
                    }),
                    Roulette => json!({
                        "bets": [], "totalBetThisRound": 0, "lastPayout": 0,
                        "sessionStats": {"totalBet": 0, "totalWon": 0, "roundsPlayed": 0},
                    }),
                };
                if let Value::Object(seat) = &mut seat {
                    seat.extend(object(rest));
                }
                self.append("players", seat);
            }
            ("player_left", _) => {
                let players: Vec<Value> =
                    self.list("players").iter().filter(|p| p["userId"] != data["userId"]).cloned().collect();
                self.set("players", players);
            }
            ("error", _) => self.take("error", data, "message"),
            ("betting_phase", game) => {
                self.set("tablePhase", "betting");
                self.take("roundNumber", data, "roundNumber");
                self.take("bettingCountdown", data, "countdown");
                match game {
                    Blackjack => self.clear(&[
                        "lastRoundResults",
                        "dealerHand",
                        "dealerValue",
                        "currentTurnUserId",
                        "insuranceTimeout",
                    ]),
                    Baccarat => self.clear(&["playerHand", "bankerHand", "lastResult"]),
                    Roulette => self.clear(&["lastRoundResult", "stagedBets"]),
                    Holdem => {}
                }
            }
            ("turn", Blackjack | Holdem) => {
                self.take("currentTurnUserId", data, "userId");
                self.take("turnTimeout", data, "timeoutSeconds");
            }
            ("card_dealt", Blackjack) => {
                if data["target"] == "dealer" {
                    self.append("dealerHand", data["card"].clone());
                    return;
                }
                let mut players = self.list("players").to_vec();
                for player in &mut players {
                    if player["userId"] == data["userId"] {
                        let mut hand = player["hand"].as_array().cloned().unwrap_or_default();
                        hand.push(data["card"].clone());
                        player["hand"] = hand.into();
                        player["handValue"] = data["handValue"].clone();
                    }
                }
                self.set("players", players);
            }
            ("dealer_reveal", Blackjack) => {
                self.all(data, &["dealerHand", "dealerValue"]);
                self.set("tablePhase", "dealer_turn");
            }
            ("round_results", Blackjack) => {
                self.set("tablePhase", "results");
                self.take("lastRoundResults", data, "results");
                self.take("dealerValue", data, "dealerValue");
            }
            ("insurance_offer", Blackjack) => {
                self.set("tablePhase", "insurance");
                self.take("insuranceTimeout", data, "timeoutSeconds");
            }
            ("insurance_resolved", Blackjack) => self.set("insuranceTimeout", Value::Null),
            ("new_hand", Holdem) => {
                self.take("handNumber", data, "handNumber");
                self.clear(&["communityCards", "pot", "sidePots", "lastHandResults"]);
            }
            ("community_cards", Holdem) => self.all(data, &["communityCards", "phase"]),
            ("hand_result", Holdem) => {
                self.set("phase", "results");
                self.take("lastHandResults", data, "results");
            }
            ("card_reveal", Baccarat) => {
                let early = data["cardIndex"].as_i64().unwrap_or_default() <= 1;
                self.set("tablePhase", if early { "dealing" } else { "drawing" });
                let hand = if data["target"] == "player" { "playerHand" } else { "bankerHand" };
                self.append(hand, data["card"].clone());
            }
            ("round_result", Baccarat | Roulette) => {
                self.set("tablePhase", "results");
                if self.game == Baccarat {
                    self.set("lastResult", data.clone());
                    self.all(data, &["playerHand", "bankerHand"]);
                } else {
                    self.set("lastRoundResult", data.clone());
                }
                self.append("history", data["result"].clone());
            }
            ("spin_result", Roulette) => {
                self.set("tablePhase", "spinning");
                self.take("spinResult", data, "result");
            }
            _ => {}
        }
    }

    /// `addStagedBet`: only while the table is taking bets.
    pub fn stage(&mut self, bet: Value) {
        if self.text("tablePhase") == "betting" {
            self.append("stagedBets", bet);
        }
    }
}
