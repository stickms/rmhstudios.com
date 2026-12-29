//! The market maker's arithmetic (`lib/predictions/lmsr.ts`, `quote.ts`): the server prices a trade with the same
//! formulas, so the words under a button say what it will do.

use crate::calc::html::{apart, isolated};
use crate::i18n::use_t;

/// A market's public state.
#[derive(Clone, Copy)]
pub struct State {
    pub yes: f64,
    pub no: f64,
    pub b: f64,
}

/// What a coin amount buys of one side.
pub struct Buy {
    pub shares: f64,
    /// YES chance, 1 to 99, afterwards.
    pub percent: i64,
}

/// What selling shares returns.
pub struct Sale {
    pub coins: i64,
    pub percent: i64,
}

impl State {
    fn cost(self, yes: f64, no: f64) -> f64 {
        let (x, y) = (yes / self.b, no / self.b);
        let m = x.max(y);
        self.b * (m + ((x - m).exp() + (y - m).exp()).ln())
    }

    pub fn percent(self) -> i64 {
        let (x, y) = (self.yes / self.b, self.no / self.b);
        let m = x.max(y);
        let (yes, no) = ((x - m).exp(), (y - m).exp());
        ((yes / (yes + no) * 100.0).round() as i64).clamp(1, 99)
    }

    /// The state with `shares` of one side added (or taken away, when negative).
    fn with(self, side_yes: bool, shares: f64) -> Self {
        if side_yes { Self { yes: self.yes + shares, ..self } } else { Self { no: self.no + shares, ..self } }
    }

    pub fn buy(self, side_yes: bool, amount: i64) -> Buy {
        let (x, y) = (self.yes / self.b, self.no / self.b);
        let m = x.max(y);
        let (ey, en) = ((x - m).exp(), (y - m).exp());
        let (own, other) = if side_yes { (ey, en) } else { (en, ey) };
        let grown = (amount as f64 / self.b).exp() * (own + other) - other;
        let shares = self.b * (grown.ln() - own.ln());
        if amount <= 0 || !shares.is_finite() || shares <= 0.0 {
            return Buy { shares: 0.0, percent: self.percent() };
        }
        Buy { shares, percent: self.with(side_yes, shares).percent() }
    }

    /// Whole coins, rounded down.
    pub fn sale(self, side_yes: bool, shares: f64) -> Sale {
        if !shares.is_finite() || shares <= 0.0 {
            return Sale { coins: 0, percent: self.percent() };
        }
        let after = self.with(side_yes, -shares);
        let coins = self.cost(self.yes, self.no) - self.cost(after.yes, after.no);
        let coins = if coins.is_finite() && coins > 0.0 { coins.floor() as i64 } else { 0 };
        Sale { coins, percent: after.percent() }
    }
}

/// `Math.round(x * 10) / 10` as text: `18.2`, `18`.
pub fn tenths(x: f64) -> String {
    let n = (x * 10.0).round() as i64;
    if n % 10 == 0 {
        return (n / 10).to_string();
    }
    [&(n / 10).to_string(), ".", &(n % 10).to_string()].concat()
}

/// `Math.round(x * 100) / 100` as text: `18.25`, `18.2`, `18`.
pub fn hundredths(x: f64) -> String {
    let text = cents(x);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// `toFixed(2)`, for what is not negative.
pub fn cents(x: f64) -> String {
    let n = (x * 100.0).round() as i64;
    let under = n % 100;
    [(n / 100).to_string().as_str(), if under < 10 { ".0" } else { "." }, &under.to_string()].concat()
}

/// What one side's press costs and could pay, in words, as html. Empty for a stake that buys nothing.
pub fn quote(state: State, side_yes: bool, amount: i64) -> String {
    let t = use_t("prediction-trades");
    let bought = state.buy(side_yes, amount);
    if bought.shares <= 0.0 {
        return String::new();
    }
    let side = if side_yes { "YES" } else { "NO" };
    let quoted = t.with(
        "quote",
        "{{side}}: {{shares}} shares, average {{price}} each; YES would move to {{percent}}%",
        &[
            ("side", &apart(side)),
            ("shares", &apart(tenths(bought.shares))),
            ("price", &apart(cents(amount as f64 / bought.shares))),
            ("percent", &apart(bought.percent)),
        ],
    );
    let stake = t
        .count(
            "stake",
            "Costs {{count}} coin. Pays about {{coins}} if {{side}} wins",
            "Costs {{count}} coins. Pays about {{coins}} if {{side}} wins",
            amount as usize,
        )
        .replace("{{coins}}", &apart(bought.shares.round() as i64))
        .replace("{{side}}", &apart(side));
    [r#"<strong dir="auto">"#, &isolated(&stake), r#"</strong> <span dir="auto">"#, &isolated(&quoted), "</span>"]
        .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVEN: State = State { yes: 0.0, no: 0.0, b: 100.0 };

    #[test]
    fn an_even_market_quotes_as_the_server_does() {
        assert_eq!(EVEN.percent(), 50);
        let buy = EVEN.buy(true, 10);
        // sharesForBudget(0, 0, 100, 'YES', 10)
        assert!((buy.shares - 19.0902).abs() < 0.001, "{}", buy.shares);
        assert_eq!(buy.percent, 55);
        assert_eq!(EVEN.buy(false, 10).percent, 45);
    }

    #[test]
    fn selling_what_was_bought_returns_no_more_than_it_cost() {
        let shares = EVEN.buy(true, 50).shares;
        let held = State { yes: shares, ..EVEN };
        let sale = held.sale(true, shares);
        assert!(sale.coins == 49 || sale.coins == 50, "{}", sale.coins);
        assert_eq!(sale.percent, 50);
        assert_eq!(held.sale(true, 0.0).coins, 0);
    }

    #[test]
    fn numbers_are_written_as_the_browser_writes_them() {
        assert_eq!(tenths(18.24), "18.2");
        assert_eq!(tenths(17.96), "18");
        assert_eq!(cents(0.5), "0.50");
        assert_eq!(hundredths(3.5), "3.5");
        assert_eq!(hundredths(30.0), "30");
        assert_eq!(cents(1.0), "1.00");
        assert_eq!(cents(0.0512), "0.05");
    }
}
