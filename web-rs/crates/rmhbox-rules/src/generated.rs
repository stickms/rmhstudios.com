// Written by gen.ts from lib/rmhbox. Do not edit.

pub mod c2s {
    pub const LOBBY_CREATE: &str = "rmhbox:lobby:create";
    pub const LOBBY_JOIN: &str = "rmhbox:lobby:join";
    pub const LOBBY_AUTO_JOIN: &str = "rmhbox:lobby:auto_join";
    pub const LOBBY_LEAVE: &str = "rmhbox:lobby:leave";
    pub const LOBBY_KICK: &str = "rmhbox:lobby:kick";
    pub const LOBBY_TRANSFER_HOST: &str = "rmhbox:lobby:transfer_host";
    pub const LOBBY_UPDATE_SETTINGS: &str = "rmhbox:lobby:update_settings";
    pub const LOBBY_END_SESSION: &str = "rmhbox:lobby:end_session";
    pub const LOBBY_TOGGLE_READY: &str = "rmhbox:lobby:toggle_ready";
    pub const LOBBY_REQUEST_PROMOTION: &str = "rmhbox:lobby:request_promotion";
    pub const LOBBY_PROMOTE_SPECTATOR: &str = "rmhbox:lobby:promote_spectator";
    pub const LOBBY_CHAT: &str = "rmhbox:lobby:chat";
    pub const LOBBY_BROWSE: &str = "rmhbox:lobby:browse";
    pub const GAME_PICK: &str = "rmhbox:game:pick";
    pub const GAME_SELECT: &str = "rmhbox:game:select";
    pub const GAME_START_VOTE: &str = "rmhbox:game:start_vote";
    pub const GAME_CAST_VOTE: &str = "rmhbox:game:cast_vote";
    pub const GAME_FORCE_SKIP: &str = "rmhbox:game:force_skip";
    pub const GAME_FORCE_END: &str = "rmhbox:game:force_end";
    pub const GAME_PAUSE_TIMER: &str = "rmhbox:game:pause_timer";
    pub const GAME_READY_TO_RENDER: &str = "rmhbox:game:ready_to_render";
    pub const GAME_SYNC_REQUEST: &str = "rmhbox:game:sync_request";
    pub const GAME_INPUT: &str = "rmhbox:game:input";
    pub const GAME_UPDATE_SETTINGS: &str = "rmhbox:game:update_settings";
    pub const GAME_CONFIRM_SETTINGS: &str = "rmhbox:game:confirm_settings";
    pub const GAME_RESET_SETTINGS: &str = "rmhbox:game:reset_settings";
    pub const LEADERBOARD_FETCH: &str = "rmhbox:leaderboard:fetch";
    pub const SPECTATOR_SELECT_PLAYER: &str = "rmhbox:spectator:select_player";
    pub const PLAYER_AWAY: &str = "rmhbox:player:away";
    pub const PLAYER_ACTIVE: &str = "rmhbox:player:active";
}

pub mod s2c {
    pub const LOBBY_CREATED: &str = "rmhbox:lobby:created";
    pub const LOBBY_STATE_SNAPSHOT: &str = "rmhbox:lobby:state_snapshot";
    pub const LOBBY_BROWSE_RESULT: &str = "rmhbox:lobby:browse_result";
    pub const LOBBY_KICKED: &str = "rmhbox:lobby:kicked";
    pub const LOBBY_DISBANDED: &str = "rmhbox:lobby:disbanded";
    pub const GAME_ACTION: &str = "rmhbox:game:action";
    pub const GAME_INSTRUCTIONS: &str = "rmhbox:game:instructions";
    pub const GAME_PRELOAD_START: &str = "rmhbox:game:preload_start";
    pub const GAME_PRELOAD_PROGRESS: &str = "rmhbox:game:preload_progress";
    pub const GAME_COUNTDOWN: &str = "rmhbox:game:countdown";
    pub const GAME_STARTED: &str = "rmhbox:game:started";
    pub const GAME_STATE_SNAPSHOT: &str = "rmhbox:game:state_snapshot";
    pub const GAME_ROUND_RESULTS: &str = "rmhbox:game:round_results";
    pub const GAME_SESSION_RESULTS: &str = "rmhbox:game:session_results";
    pub const GAME_VOTE_STARTED: &str = "rmhbox:game:vote_started";
    pub const GAME_VOTE_UPDATE: &str = "rmhbox:game:vote_update";
    pub const GAME_VOTE_RESULT: &str = "rmhbox:game:vote_result";
    pub const GAME_SETTINGS_OPENED: &str = "rmhbox:game:settings_opened";
    pub const GAME_SETTINGS_UPDATED: &str = "rmhbox:game:settings_updated";
    pub const LEADERBOARD_DATA: &str = "rmhbox:leaderboard:data";
    pub const SPECTATOR_TARGET_STATE: &str = "rmhbox:spectator:target_state";
    pub const NOT_IN_LOBBY: &str = "rmhbox:lobby:not_in_lobby";
    pub const PEERS_WAITING: &str = "rmhbox:peers:waiting";
    pub const ERROR: &str = "rmhbox:error";
}

pub mod constants {
    pub const ABSOLUTE_MAX_PLAYERS: i64 = 16;
    pub const CC_CATEGORIES_PER_ROUND: i64 = 5;
    pub const CC_CRASH_BONUS: i64 = 2;
    pub const CC_CRASH_PENALTY: i64 = -1;
    pub const CC_CRASH_RESOLUTION: i64 = 5;
    pub const CC_CRASH_THRESHOLD_PERCENT: i64 = 50;
    pub const CC_FUZZY_THRESHOLD: f64 = 0.85;
    pub const CC_INPUT_DURATION: i64 = 60;
    pub const CC_MAX_ANSWER_LENGTH: i64 = 50;
    pub const CC_MAX_CRASHES: i64 = 5;
    pub const CC_PEER_REVIEW_DURATION: i64 = 30;
    pub const CC_REVEAL: i64 = 3;
    pub const CC_ROUND_RESULTS: i64 = 8;
    pub const CC_SAVE_DEBOUNCE: i64 = 500;
    pub const CC_SHARED_POINTS: i64 = 5;
    pub const CC_TOTAL_ROUNDS: i64 = 2;
    pub const CC_UNIQUE_POINTS: i64 = 10;
    pub const CHAT_HISTORY_LENGTH: i64 = 100;
    pub const CHAT_MAX_LENGTH: i64 = 200;
    pub const COUNTDOWN_SECONDS: i64 = 3;
    pub const DEFAULT_INSTRUCTION_DURATION_SECONDS: i64 = 15;
    pub const DEFAULT_MAX_PLAYERS: i64 = 8;
    pub const DEFAULT_MAX_SPECTATORS: i64 = 20;
    pub const DISCONNECT_GRACE_PERIOD_MS: i64 = 120000;
    pub const EC_CLOSE_THRESHOLD: f64 = 0.6;
    pub const EC_EMOJI_PALETTE_SIZE: i64 = 200;
    pub const EC_FIRST_GUESS_POINTS: i64 = 300;
    pub const EC_FUZZY_MATCH_THRESHOLD: f64 = 0.8;
    pub const EC_MAX_EMOJIS: i64 = 6;
    pub const EC_MAX_GUESSES_PER_PLAYER: i64 = 15;
    pub const EC_MAX_GUESS_LENGTH: i64 = 200;
    pub const EC_MAX_ROUNDS: i64 = 6;
    pub const EC_MIN_POPULARITY: i64 = 40;
    pub const EC_MOVIE_CHOICES_COUNT: i64 = 3;
    pub const EC_MOVIE_SELECTION_SECONDS: i64 = 15;
    pub const EC_OTHER_GUESS_POINTS: i64 = 75;
    pub const EC_PRODUCER_ASSIGNMENT_SECONDS: i64 = 2;
    pub const EC_PRODUCER_BASE_POINTS: i64 = 100;
    pub const EC_PRODUCER_DISCONNECT_WAIT_SECONDS: i64 = 10;
    pub const EC_PRODUCER_SPEED_BONUS: i64 = 10;
    pub const EC_ROUND_DURATION_SECONDS: i64 = 45;
    pub const EC_ROUND_RESULTS_SECONDS: i64 = 5;
    pub const EC_SECOND_GUESS_POINTS: i64 = 150;
    pub const EC_TRANSITION_SECONDS: i64 = 1;
    pub const FF_ANSWER_DURATION_SECONDS: i64 = 20;
    pub const FF_ANSWER_REVEAL_SECONDS: i64 = 4;
    pub const FF_EASY_MULTIPLIER: f64 = 0.8;
    pub const FF_HARD_MULTIPLIER: f64 = 1.5;
    pub const FF_MEDIUM_MULTIPLIER: i64 = 1;
    pub const FF_PAUSE_SECONDS: i64 = 1;
    pub const FF_POT_MIN_VALUE: i64 = 100;
    pub const FF_POT_START_VALUE: i64 = 1000;
    pub const FF_POT_TICK_INTERVAL_MS: i64 = 1000;
    pub const FF_POT_TICK_VALUE: i64 = 50;
    pub const FF_QUESTION_REVEAL_SECONDS: i64 = 2;
    pub const FF_SCORE_FLOOR: i64 = -500;
    pub const FF_SPEED_BONUS: i64 = 100;
    pub const FF_TOTAL_QUESTIONS: i64 = 8;
    pub const GAME_DISCONNECT_GRACE_MS: i64 = 15000;
    pub const GAME_SETTINGS_POST_VOTE_TIMEOUT: i64 = 30;
    pub const HEARTBEAT_INTERVAL_MS: i64 = 10000;
    pub const LOBBY_ABSOLUTE_TIMEOUT_MS: i64 = 1800000;
    pub const LOBBY_EMPTY_TIMEOUT_MS: i64 = 120000;
    pub const LOBBY_GC_INTERVAL_MS: i64 = 60000;
    pub const LOBBY_IDLE_TIMEOUT_MS: i64 = 900000;
    pub const MAX_GAME_SETTINGS_PER_MINIGAME: i64 = 20;
    pub const MAX_SPECTATORS: i64 = 50;
    pub const MIN_PLAYERS: i64 = 2;
    pub const MM_AUCTION_DURATION_SECONDS: i64 = 60;
    pub const MM_BID_INCREMENT: i64 = 50;
    pub const MM_CANVAS_SIZE: i64 = 400;
    pub const MM_COLOR_PALETTE: &[&str] = &["#1a1a2e", "#e0e0f0", "#f87171", "#4ade80", "#60a5fa", "#fbbf24", "#fb923c", "#c084fc"];
    pub const MM_DEFAULT_ROUNDS: i64 = 3;
    pub const MM_DRAWING_DURATION_SECONDS: i64 = 60;
    pub const MM_GALLERY_DURATION_SECONDS: i64 = 15;
    pub const MM_INVESTMENT_BONUS: i64 = 50;
    pub const MM_MAX_POINTS_PER_STROKE: i64 = 2;
    pub const MM_MAX_STROKES: i64 = 5;
    pub const MM_MIN_POINTS_PER_STROKE: i64 = 2;
    pub const MM_MIN_STROKE_DURATION_MS: i64 = 100;
    pub const MM_PARTICIPATION_POINTS: i64 = 100;
    pub const MM_PROMPT_REVEAL_SECONDS: i64 = 3;
    pub const MM_RANK_1_POINTS: i64 = 500;
    pub const MM_RANK_2_POINTS: i64 = 350;
    pub const MM_RANK_3_POINTS: i64 = 250;
    pub const MM_RESULTS_DURATION_SECONDS: i64 = 10;
    pub const MM_STARTING_CURRENCY: i64 = 1000;
    pub const MM_STROKE_WIDTH: i64 = 4;
    pub const PRELOAD_TIMEOUT_MS: i64 = 30000;
    pub const RESULTS_DISPLAY_SECONDS: i64 = 10;
    pub const ROOM_CODE_ALPHABET: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    pub const ROOM_CODE_LENGTH: i64 = 6;
    pub const RT_COMMON_POINTS: i64 = 20;
    pub const RT_INPUT_DURATION: i64 = 45;
    pub const RT_INTERMISSION_DURATION: i64 = 10;
    pub const RT_INVALID_PENALTY: i64 = -10;
    pub const RT_MAX_FREQ_RANK: i64 = 5000;
    pub const RT_MAX_SUBMISSIONS: i64 = 30;
    pub const RT_MAX_WORD_LEN: i64 = 30;
    pub const RT_MIN_RHYMES: i64 = 15;
    pub const RT_MIN_WORD_LEN: i64 = 2;
    pub const RT_MULTI_SYLLABLE_BONUS: i64 = 20;
    pub const RT_RARE_POINTS: i64 = 90;
    pub const RT_ROUND_START_DURATION: i64 = 2;
    pub const RT_SCORING_DURATION: i64 = 10;
    pub const RT_SPEED_BONUS: i64 = 10;
    pub const RT_TOTAL_ROUNDS: i64 = 3;
    pub const RT_UNCOMMON_POINTS: i64 = 50;
    pub const UA_ASSASSIN: i64 = 1;
    pub const UA_ASSASSIN_PENALTY: i64 = -100;
    pub const UA_BYSTANDER: i64 = 7;
    pub const UA_CLUE_EFFICIENCY: i64 = 20;
    pub const UA_CORRECT_GUESS: i64 = 50;
    pub const UA_FIRST_TEAM_AGENTS: i64 = 9;
    pub const UA_GRID_COLS: i64 = 5;
    pub const UA_GRID_SIZE: i64 = 25;
    pub const UA_LOSE: i64 = 100;
    pub const UA_MAX_PASSES: i64 = 6;
    pub const UA_MAX_UNLIMITED: i64 = 25;
    pub const UA_OPERATIVE_TIMEOUT: i64 = 120;
    pub const UA_SECOND_TEAM_AGENTS: i64 = 8;
    pub const UA_SETUP_DURATION: i64 = 2;
    pub const UA_SPYMASTER_TIMEOUT: i64 = 90;
    pub const UA_TURN_TRANSITION: i64 = 3;
    pub const UA_WIN: i64 = 500;
    pub const UA_WIN_OPERATIVE: i64 = 500;
    pub const UE_CHAR_WRITTEN_BONUS: i64 = 1;
    pub const UE_CORRECT_MATCH_BONUS: i64 = 200;
    pub const UE_DISCONNECT_TURN_WAIT_SECONDS: i64 = 15;
    pub const UE_EDIT_TIMEOUT_SECONDS: i64 = 30;
    pub const UE_FALSE_MATCH_CAUSED_BONUS: i64 = 300;
    pub const UE_MAX_EDIT_WORD_LENGTH: i64 = 30;
    pub const UE_MAX_PLAYERS: i64 = 10;
    pub const UE_MAX_SENTENCE_LENGTH: i64 = 200;
    pub const UE_MIN_PLAYERS: i64 = 4;
    pub const UE_MIN_SENTENCE_LENGTH: i64 = 10;
    pub const UE_REQUIRED_EDITS_PER_ROUND: i64 = 2;
    pub const UE_REVEAL_DURATION_SECONDS: i64 = 10;
    pub const UE_WORD_EDITED_BONUS: i64 = 50;
    pub const UE_WRITE_TIMEOUT_SECONDS: i64 = 45;
    pub const VOTE_CANDIDATE_COUNT: i64 = 5;
    pub const VOTE_DURATION_SECONDS: i64 = 30;
    pub const WR_CACHE_MAX: i64 = 500;
    pub const WR_CACHE_TTL: i64 = 600000;
    pub const WR_DNF_BASE: i64 = 50;
    pub const WR_DNF_CLICK_BONUS: i64 = 10;
    pub const WR_EFFICIENCY_BONUS: i64 = 50;
    pub const WR_FINISH_BASE: i64 = 500;
    pub const WR_MAX_PAIR_POOL: i64 = 200;
    pub const WR_MAX_PATH: i64 = 8;
    pub const WR_MIN_PATH: i64 = 3;
    pub const WR_NAV_DURATION: i64 = 180;
    pub const WR_NAV_RATE_LIMIT: i64 = 3;
    pub const WR_ONE_AWAY: i64 = 200;
    pub const WR_RESULTS: i64 = 8;
    pub const WR_REVEAL: i64 = 5;
    pub const WR_SPEED_BONUS_PER_SEC: i64 = 5;
    pub const WR_TOTAL_ROUNDS: i64 = 3;
    pub const WW_MATCHUP_RESULTS_DURATION: i64 = 5;
    pub const WW_MAX_ANSWER_LENGTH: i64 = 200;
    pub const WW_MAX_MATCHUP_POINTS: i64 = 1000;
    pub const WW_PROMPTS_PER_PLAYER: i64 = 2;
    pub const WW_PROMPT_REVEAL_DURATION: i64 = 3;
    pub const WW_ROUND_RESULTS_DURATION: i64 = 8;
    pub const WW_SAFETY_QUIP: &str = "(no answer submitted)";
    pub const WW_TOTAL_ROUNDS: i64 = 2;
    pub const WW_VOTING_DURATION: i64 = 15;
    pub const WW_WITWHAM_BONUS: i64 = 500;
    pub const WW_WRITING_DURATION: i64 = 60;
}

use crate::types::{Minigame, Setting, Value};

pub static MINIGAMES: &[Minigame] = &[
    Minigame {
        id: "rhyme-time",
        display_name: "Rhyme Time",
        description: "High-speed vocabulary sprint. Race to type valid rhymes — common rhymes score low, rare ones score big!",
        category: "word",
        icon: "mic-vocal",
        min_players: 2,
        max_players: 16,
        estimated_seconds: 171,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["word", "speed", "competitive", "vocabulary"],
        settings: &[
            Setting { key: "totalRounds", kind: "integer", label: "Number of Rounds", description: "How many rounds of rhyming to play", default: Value::Num(3.0), min: Some(1.0), max: Some(5.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "inputDuration", kind: "integer", label: "Round Duration (seconds)", description: "Time players have to submit rhymes each round", default: Value::Num(45.0), min: Some(20.0), max: Some(90.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "maxSubmissions", kind: "integer", label: "Max Submissions", description: "Maximum number of rhymes a player can submit per round", default: Value::Num(30.0), min: Some(10.0), max: Some(50.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "enableSpeedBonus", kind: "boolean", label: "Speed Bonus", description: "Award bonus points for submitting rare rhymes first", default: Value::Bool(true), min: None, max: None, step: None, options: &[], max_length: None },
            Setting { key: "enableMultiSyllableBonus", kind: "boolean", label: "Multi-Syllable Bonus", description: "Award bonus points for rhymes with more syllables than the root word", default: Value::Bool(true), min: None, max: None, step: None, options: &[], max_length: None },
            Setting { key: "invalidPenalty", kind: "integer", label: "Invalid Rhyme Penalty", description: "Points deducted for submitting a non-rhyming word", default: Value::Num(-10.0), min: Some(-50.0), max: Some(0.0), step: Some(10.0), options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "undercover-agent",
        display_name: "Undercover Agent",
        description: "Team-based word-association espionage. Spymasters give clues, Operatives guess tiles. Avoid the Assassin!",
        category: "word",
        icon: "shield-check",
        min_players: 4,
        max_players: 16,
        estimated_seconds: 180,
        supports_teams: true,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["word", "teams", "strategy", "deduction"],
        settings: &[
            Setting { key: "enableAssassin", kind: "boolean", label: "Assassin Tile", description: "Include the instant-loss assassin tile on the board", default: Value::Bool(true), min: None, max: None, step: None, options: &[], max_length: None },
            Setting { key: "turnTimers", kind: "boolean", label: "Turn Timers", description: "Limit each clue and guessing turn. The host can switch this on or off during the game.", default: Value::Bool(true), min: None, max: None, step: None, options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "category-crash",
        display_name: "Category Crash",
        description: "Brainstorming showdown! Fill categories with a random letter, then crash your opponents' answers.",
        category: "word",
        icon: "list-collapse",
        min_players: 3,
        max_players: 16,
        estimated_seconds: 212,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "join_next_subround",
        tags: &["word", "categories"],
        settings: &[
            Setting { key: "totalRounds", kind: "integer", label: "Number of Rounds", description: "How many rounds to play", default: Value::Num(2.0), min: Some(1.0), max: Some(4.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "inputDuration", kind: "integer", label: "Brainstorm Duration (seconds)", description: "Time to fill in answers for all categories", default: Value::Num(60.0), min: Some(30.0), max: Some(120.0), step: Some(10.0), options: &[], max_length: None },
            Setting { key: "categoriesPerRound", kind: "integer", label: "Categories Per Round", description: "Number of categories to fill in each round", default: Value::Num(5.0), min: Some(3.0), max: Some(7.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "peerReviewDuration", kind: "integer", label: "Peer Review Duration (seconds)", description: "Time for players to review and challenge answers", default: Value::Num(30.0), min: Some(15.0), max: Some(60.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "crashThreshold", kind: "integer", label: "Crash Threshold (%)", description: "Percentage of votes needed to reject a contested answer", default: Value::Num(50.0), min: Some(30.0), max: Some(80.0), step: Some(5.0), options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "wiki-race",
        display_name: "Wiki-Race",
        description: "Competitive scavenger hunt through Wikipedia. Navigate from start to target using only internal links!",
        category: "trivia",
        icon: "globe",
        min_players: 2,
        max_players: 10,
        estimated_seconds: 193,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["trivia", "race"],
        settings: &[
            Setting { key: "totalRounds", kind: "integer", label: "Number of Rounds", description: "How many rounds of racing to play", default: Value::Num(3.0), min: Some(1.0), max: Some(5.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "navDuration", kind: "integer", label: "Race Duration (seconds)", description: "Total time to navigate from start article to target", default: Value::Num(180.0), min: Some(60.0), max: Some(300.0), step: Some(15.0), options: &[], max_length: None },
            Setting { key: "enableEfficiencyBonus", kind: "boolean", label: "Efficiency Bonus", description: "Award bonus points for reaching the target in fewer clicks", default: Value::Bool(true), min: None, max: None, step: None, options: &[], max_length: None },
            Setting { key: "enableOneAwayPoints", kind: "boolean", label: "\"One Away\" Points", description: "Award consolation points to players who were one click from the target", default: Value::Bool(true), min: None, max: None, step: None, options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "wit-war",
        display_name: "Wit-War",
        description: "Battle of wits! Write funny answers to prompts, then vote head-to-head for the best response.",
        category: "word",
        icon: "swords",
        min_players: 3,
        max_players: 16,
        estimated_seconds: 240,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["word", "creative", "voting", "comedy"],
        settings: &[
            Setting { key: "totalRounds", kind: "integer", label: "Number of Rounds", description: "How many rounds of prompt matchups to play", default: Value::Num(2.0), min: Some(1.0), max: Some(3.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "writingDuration", kind: "integer", label: "Writing Duration (seconds)", description: "Time players have to write answers to their prompts", default: Value::Num(60.0), min: Some(30.0), max: Some(120.0), step: Some(10.0), options: &[], max_length: None },
            Setting { key: "votingDuration", kind: "integer", label: "Voting Duration (seconds)", description: "Time to vote on each head-to-head matchup", default: Value::Num(15.0), min: Some(10.0), max: Some(30.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "packCode", kind: "text", label: "Custom Prompt Pack", description: "Optional 6-character community pack code (leave empty for the built-in prompts)", default: Value::Text(""), min: None, max: None, step: None, options: &[], max_length: Some(6.0) }
        ],
    },
    Minigame {
        id: "fact-or-friction",
        display_name: "Fact or Friction",
        description: "High-stakes trivia where wrong answers cost you! Race to answer for maximum points, but one mistake deducts from your score.",
        category: "trivia",
        icon: "flame",
        min_players: 2,
        max_players: 16,
        estimated_seconds: 176,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "join_next_subround",
        tags: &["trivia", "risk", "speed", "knowledge"],
        settings: &[
            Setting { key: "totalQuestions", kind: "integer", label: "Number of Questions", description: "How many trivia questions to play", default: Value::Num(8.0), min: Some(4.0), max: Some(12.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "answerDuration", kind: "integer", label: "Answer Duration (seconds)", description: "Time players have to lock in their answer each round", default: Value::Num(20.0), min: Some(10.0), max: Some(45.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "potStartValue", kind: "integer", label: "Starting Pot Value", description: "Points in the pot at the start of each question", default: Value::Num(1000.0), min: Some(500.0), max: Some(2000.0), step: Some(100.0), options: &[], max_length: None },
            Setting { key: "enableScoreFloor", kind: "boolean", label: "Score Floor", description: "Prevent players from going below -500 points", default: Value::Bool(true), min: None, max: None, step: None, options: &[], max_length: None },
            Setting { key: "difficulty", kind: "select", label: "Difficulty", description: "Difficulty of the trivia questions", default: Value::Text("mixed"), min: None, max: None, step: None, options: &["easy", "medium", "hard", "mixed"], max_length: None }
        ],
    },
    Minigame {
        id: "undercover-editor",
        display_name: "Undercover Editor",
        description: "Write stories together — but each story has a secret editor making subtle changes. Can you figure out who edited which story?",
        category: "creative",
        icon: "pencil",
        min_players: 4,
        max_players: 10,
        estimated_seconds: 300,
        supports_teams: false,
        instruction_seconds: 20,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["social-deduction", "writing", "creative", "deception"],
        settings: &[
            Setting { key: "writeTimeout", kind: "integer", label: "Write Duration (seconds)", description: "Time to write a sentence each round", default: Value::Num(45.0), min: Some(30.0), max: Some(90.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "editTimeout", kind: "integer", label: "Edit Duration (seconds)", description: "Time for the Editor to make their 2-word edit", default: Value::Num(30.0), min: Some(15.0), max: Some(60.0), step: Some(5.0), options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "minimalist-masterpiece",
        display_name: "Minimalist Masterpiece",
        description: "Draw with a limited number of strokes, then bid to invest in the art you think is best! The best painters and savviest investors win.",
        category: "creative",
        icon: "brush",
        min_players: 3,
        max_players: 12,
        estimated_seconds: 148,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["creative", "drawing", "auction", "competitive"],
        settings: &[
            Setting { key: "roundCount", kind: "integer", label: "Number of Rounds", description: "Number of drawing/auction rounds to play", default: Value::Num(3.0), min: Some(1.0), max: Some(5.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "drawingDuration", kind: "integer", label: "Drawing Duration (seconds)", description: "Time the artist has to draw a single prompt", default: Value::Num(60.0), min: Some(20.0), max: Some(90.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "maxStrokes", kind: "integer", label: "Max Strokes", description: "Maximum number of brush strokes allowed per drawing", default: Value::Num(5.0), min: Some(5.0), max: Some(30.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "auctionDuration", kind: "integer", label: "Auction Duration (seconds)", description: "Time for the bidding phase on each artwork", default: Value::Num(60.0), min: Some(15.0), max: Some(60.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "startingCurrency", kind: "integer", label: "Starting Currency", description: "Amount of currency each player starts with", default: Value::Num(1000.0), min: Some(200.0), max: Some(1000.0), step: Some(50.0), options: &[], max_length: None },
            Setting { key: "bidIncrement", kind: "integer", label: "Minimum Bid Increment", description: "Minimum amount above the current bid", default: Value::Num(50.0), min: Some(10.0), max: Some(100.0), step: Some(5.0), options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "emoji-cinema",
        display_name: "Emoji Cinema",
        description: "Describe movies using only emojis! Race to guess what film the Producer is depicting.",
        category: "word",
        icon: "clapperboard",
        min_players: 3,
        max_players: 12,
        estimated_seconds: 180,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "join_next_subround",
        tags: &["word", "creative", "speed", "movies", "guessing"],
        settings: &[
            Setting { key: "maxRounds", kind: "integer", label: "Number of Rounds", description: "Number of emoji-encoding rounds to play", default: Value::Num(6.0), min: Some(2.0), max: Some(6.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "roundDuration", kind: "integer", label: "Encoding Duration (seconds)", description: "Time the encoder has to build their emoji sequence", default: Value::Num(45.0), min: Some(20.0), max: Some(90.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "maxEmojis", kind: "integer", label: "Max Emojis", description: "Maximum number of emojis the encoder can use", default: Value::Num(6.0), min: Some(3.0), max: Some(12.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "maxGuessesPerPlayer", kind: "integer", label: "Guesses Per Player", description: "Maximum guesses each player can submit per round", default: Value::Num(15.0), min: Some(1.0), max: Some(20.0), step: Some(1.0), options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "ranking-file",
        display_name: "Ranking File",
        description: "Put five things in order, from planets by size to inventions by year. The closest to the official order wins.",
        category: "trivia",
        icon: "list-ordered",
        min_players: 3,
        max_players: 12,
        estimated_seconds: 240,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "join_next_subround",
        tags: &["trivia", "ranking"],
        settings: &[
            Setting { key: "totalRounds", kind: "integer", label: "Number of Rounds", description: "How many sets to put in order", default: Value::Num(5.0), min: Some(3.0), max: Some(8.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "roundSeconds", kind: "integer", label: "Seconds per Round", description: "Time to order the five items and lock in", default: Value::Num(45.0), min: Some(20.0), max: Some(90.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "category", kind: "select", label: "Category", description: "Which kind of sets to draw from", default: Value::Text("all"), min: None, max: None, step: None, options: &["all", "science", "geography", "history", "culture"], max_length: None }
        ],
    },
    Minigame {
        id: "sequence-sam",
        display_name: "Sequence Sam",
        description: "Watch four pads light up in order, then play the sequence back. Each round adds one step.",
        category: "action",
        icon: "grid-2x2",
        min_players: 2,
        max_players: 10,
        estimated_seconds: 240,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["action", "memory"],
        settings: &[
            Setting { key: "rounds", kind: "integer", label: "Number of Rounds", description: "Each round adds one step to the sequence", default: Value::Num(8.0), min: Some(5.0), max: Some(12.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "recallSeconds", kind: "integer", label: "Seconds to Play Back", description: "Time to tap the sequence once it has been shown", default: Value::Num(20.0), min: Some(10.0), max: Some(40.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "stepMs", kind: "integer", label: "Step Length (ms)", description: "600 is the normal show; 900 is a slower show for everyone", default: Value::Num(600.0), min: Some(600.0), max: Some(900.0), step: Some(300.0), options: &[], max_length: None }
        ],
    },
    Minigame {
        id: "human-keyboard",
        display_name: "Human Keyboard",
        description: "The alphabet is shared out between you. Type one sentence together, each pressing only the letters you hold, before the keys are shuffled again.",
        category: "action",
        icon: "keyboard",
        min_players: 3,
        max_players: 10,
        estimated_seconds: 120,
        supports_teams: true,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["action", "cooperative"],
        settings: &[
            Setting { key: "rounds", kind: "integer", label: "Number of Rounds", description: "One sentence per round, with a fresh deal of the letters each round", default: Value::Num(2.0), min: Some(1.0), max: Some(3.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "reshuffleSeconds", kind: "integer", label: "Seconds Between Reshuffles", description: "How often the letters are dealt out again", default: Value::Num(8.0), min: Some(6.0), max: Some(15.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "packCode", kind: "text", label: "Custom Pack", description: "Optional 6-character community pack code (leave empty for the built-in sentences)", default: Value::Text(""), min: None, max: None, step: None, options: &[], max_length: Some(6.0) }
        ],
    },
    Minigame {
        id: "identity-crisis",
        display_name: "Identity Crisis",
        description: "Everyone can see who you are but you. Ask the table yes-or-no questions to work out your own identity.",
        category: "word",
        icon: "user-search",
        min_players: 3,
        max_players: 10,
        estimated_seconds: 420,
        supports_teams: false,
        instruction_seconds: 15,
        preload_images: &[],
        preload_sounds: &[],
        preload_data: &[],
        preload_bytes: 0,
        join_policy: "spectate_only",
        tags: &["word", "deduction"],
        settings: &[
            Setting { key: "questionsPerPlayer", kind: "integer", label: "Questions Per Player", description: "How many yes-or-no questions each player may ask about themselves", default: Value::Num(3.0), min: Some(2.0), max: Some(5.0), step: Some(1.0), options: &[], max_length: None },
            Setting { key: "askSeconds", kind: "integer", label: "Seconds to Ask", description: "Time the asker has to type a question", default: Value::Num(20.0), min: Some(10.0), max: Some(40.0), step: Some(5.0), options: &[], max_length: None },
            Setting { key: "hardIdentities", kind: "boolean", label: "Hard Identities", description: "Include lesser-known people and characters", default: Value::Bool(false), min: None, max: None, step: None, options: &[], max_length: None },
            Setting { key: "packCode", kind: "text", label: "Custom Pack", description: "Optional 6-character community pack code (leave empty for the built-in identities)", default: Value::Text(""), min: None, max: None, step: None, options: &[], max_length: Some(6.0) }
        ],
    },
];
