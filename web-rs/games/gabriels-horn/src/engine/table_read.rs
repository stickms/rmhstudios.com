//! The table read (`table-read.ts`): what one seat did in a game, and the three figures made of it.

use serde::{Deserialize, Serialize};

use super::data::RULES;

/// Counts are whole; they are kept as script keeps them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Acc {
    pub claims: f64,
    pub lies: f64,
    pub calls: f64,
    pub calls_correct: f64,
    pub lie_claim_ms: f64,
    pub truth_claim_ms: f64,
}

impl Acc {
    pub fn record_claim(&mut self, lie: bool, ms: f64) {
        let ms = (ms + 0.5).floor().clamp(0.0, RULES.max_claim_ms);
        self.claims += 1.0;
        if lie {
            self.lies += 1.0;
            self.lie_claim_ms += ms;
        } else {
            self.truth_claim_ms += ms;
        }
    }

    pub fn record_call(&mut self, correct: bool) {
        self.calls += 1.0;
        if correct {
            self.calls_correct += 1.0;
        }
    }

    pub fn summary(&self) -> Summary {
        let truths = self.claims - self.lies;
        Summary {
            bluff_rate: (self.claims > 0.0).then_some(self.lies / self.claims),
            call_accuracy: (self.calls > 0.0).then_some(self.calls_correct / self.calls),
            tell_seconds: (self.lies > 0.0 && truths > 0.0)
                .then_some((self.lie_claim_ms / self.lies - self.truth_claim_ms / truths) / 1000.0),
        }
    }
}

/// A figure is None when there is nothing to make it of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub bluff_rate: Option<f64>,
    pub call_accuracy: Option<f64>,
    pub tell_seconds: Option<f64>,
}

/// The mean of each figure over everyone who has one.
pub fn average(rows: &[Acc]) -> Summary {
    let all: Vec<Summary> = rows.iter().map(Acc::summary).collect();
    let mean = |pick: fn(&Summary) -> Option<f64>| {
        let (mut sum, mut n) = (0.0, 0.0);
        for value in all.iter().filter_map(pick) {
            sum += value;
            n += 1.0;
        }
        (n > 0.0).then_some(sum / n)
    };
    Summary {
        bluff_rate: mean(|s| s.bluff_rate),
        call_accuracy: mean(|s| s.call_accuracy),
        tell_seconds: mean(|s| s.tell_seconds),
    }
}
