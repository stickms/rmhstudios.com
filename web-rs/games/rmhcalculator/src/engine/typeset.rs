//! `lib/rmhcalculator/typeset.ts`: an expression as the keypad writes it, as a MathML tree. A wrong typesetting is
//! worse than none, so on any doubt there is none.

use serde::{Deserialize, Serialize};

use super::js;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Node {
    Mn {
        v: String,
    },
    Mi {
        v: String,
    },
    Mo {
        v: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fence: bool,
    },
    Mrow {
        c: Vec<Node>,
    },
    Mfrac {
        n: Box<Node>,
        d: Box<Node>,
    },
    Msup {
        b: Box<Node>,
        e: Box<Node>,
    },
    Msqrt {
        c: Box<Node>,
    },
}

pub const MAX_LENGTH: usize = 200;
/// A deeper nest than any expression of 200 characters that means something.
const DEPTH: u32 = 120;

const FUNCTIONS: [&str; 10] = ["sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "sqrt", "abs"];
const MINUS: &str = "\u{2212}";
const TIMES: &str = "\u{d7}";
const APPLY: &str = "\u{2061}";
const INVISIBLE_TIMES: &str = "\u{2062}";

enum Token {
    Num(String),
    Name(String),
    Fn(String),
    Op(char),
    Open,
    Close,
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

fn tokenize(mut rest: &str) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    while let Some(c) = rest.chars().next() {
        let mut taken = c.len_utf8();
        if c == ' ' || c == '\t' {
        } else if c.is_ascii_digit() || (c == '.' && digits(&rest[1..]) > 0) {
            taken = digits(rest);
            if rest[taken..].starts_with('.') && digits(&rest[taken + 1..]) > 0 {
                taken += 1 + digits(&rest[taken + 1..]);
            }
            out.push(Token::Num(rest[..taken].into()));
        } else if c.is_ascii_alphabetic() {
            taken = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
            let word = &rest[..taken];
            if FUNCTIONS.contains(&word) {
                out.push(Token::Fn(word.into()));
            } else if word == "pi" {
                out.push(Token::Name("\u{3c0}".into()));
            } else if word.len() == 1 {
                out.push(Token::Name(word.into()));
            } else {
                return None;
            }
        } else if "+-*/^!%".contains(c) {
            out.push(Token::Op(c));
        } else if c == '(' {
            out.push(Token::Open);
        } else if c == ')' {
            out.push(Token::Close);
        } else {
            return None;
        }
        rest = &rest[taken..];
    }
    Some(out)
}

fn mo(v: &str) -> Node {
    Node::Mo { v: v.into(), fence: false }
}

fn fence(v: &str) -> Node {
    Node::Mo { v: v.into(), fence: true }
}

fn is_mo(node: &Node, what: &str) -> bool {
    matches!(node, Node::Mo { v, .. } if v == what)
}

fn bracketed(node: &Node) -> bool {
    let Node::Mrow { c } = node else { return false };
    c.len() >= 3
        && matches!(&c[0], Node::Mo { v, fence: true } if v == "(")
        && c.last().is_some_and(|last| is_mo(last, ")"))
}

/// A node that reads as one group, which a fraction may take whole.
fn single(node: &Node) -> bool {
    let Node::Mrow { c } = node else { return true };
    if c.len() <= 1 || bracketed(node) {
        return true;
    }
    let (first, second, last) = (&c[0], &c[1], &c[c.len() - 1]);
    if is_mo(second, APPLY) || (is_mo(first, "|") && is_mo(last, "|")) {
        return true;
    }
    c.len() == 2 && (is_mo(last, "!") || is_mo(last, "%")) && single(first)
}

fn unbracket(node: Node) -> Node {
    if !bracketed(&node) {
        return node;
    }
    match node {
        Node::Mrow { mut c } => {
            c.pop();
            c.remove(0);
            row(c)
        }
        other => other,
    }
}

fn row(mut c: Vec<Node>) -> Node {
    if c.len() == 1 { c.remove(0) } else { Node::Mrow { c } }
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    deep: u32,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.at)
    }

    fn take(&mut self) -> Option<&'a Token> {
        self.at += 1;
        self.tokens.get(self.at - 1)
    }

    fn op(&self, one_of: &str) -> Option<char> {
        match self.peek() {
            Some(Token::Op(c)) if one_of.contains(*c) => Some(*c),
            _ => None,
        }
    }

    fn sum(&mut self) -> Option<Node> {
        let mut parts = vec![self.product()?];
        while let Some(op) = self.op("+-") {
            self.at += 1;
            parts.push(mo(if op == '-' { MINUS } else { "+" }));
            parts.push(self.product()?);
        }
        Some(row(parts))
    }

    fn product(&mut self) -> Option<Node> {
        let mut parts = vec![self.unary()?];
        loop {
            if let Some(op) = self.op("*/") {
                self.at += 1;
                let right = self.unary()?;
                let left = parts.pop()?;
                if op == '/' && single(&left) && single(&right) {
                    parts.push(Node::Mfrac { n: Box::new(unbracket(left)), d: Box::new(unbracket(right)) });
                } else {
                    parts.extend([left, mo(if op == '*' { TIMES } else { "/" }), right]);
                }
                continue;
            }
            match self.peek() {
                Some(Token::Name(_) | Token::Fn(_) | Token::Open) => {
                    parts.push(mo(INVISIBLE_TIMES));
                    parts.push(self.unary()?);
                }
                Some(Token::Num(_)) => return None,
                _ => return Some(row(parts)),
            }
        }
    }

    fn unary(&mut self) -> Option<Node> {
        self.deep += 1;
        if self.deep > DEPTH {
            return None;
        }
        let out = match self.op("+-") {
            Some(op) => {
                self.at += 1;
                let sign = mo(if op == '-' { MINUS } else { "+" });
                Node::Mrow { c: vec![sign, self.unary()?] }
            }
            None => self.power()?,
        };
        self.deep -= 1;
        Some(out)
    }

    fn power(&mut self) -> Option<Node> {
        let base = self.postfix()?;
        if self.op("^").is_none() {
            return Some(base);
        }
        self.at += 1;
        Some(Node::Msup { b: Box::new(base), e: Box::new(unbracket(self.unary()?)) })
    }

    fn postfix(&mut self) -> Option<Node> {
        let mut node = self.primary()?;
        while let Some(op) = self.op("!%") {
            self.at += 1;
            node = Node::Mrow { c: vec![node, mo(&op.to_string())] };
        }
        Some(node)
    }

    /// What stands between the brackets that must come next.
    fn group(&mut self) -> Option<Node> {
        let Token::Open = self.take()? else { return None };
        let inner = self.sum()?;
        let Token::Close = self.take()? else { return None };
        Some(inner)
    }

    fn primary(&mut self) -> Option<Node> {
        Some(match self.take()? {
            Token::Num(v) => Node::Mn { v: v.clone() },
            Token::Name(v) => Node::Mi { v: v.clone() },
            Token::Open => {
                self.at -= 1;
                let inner = self.group()?;
                Node::Mrow { c: vec![fence("("), inner, fence(")")] }
            }
            Token::Fn(name) => {
                let inner = self.group()?;
                match name.as_str() {
                    "sqrt" => Node::Msqrt { c: Box::new(inner) },
                    "abs" => Node::Mrow { c: vec![fence("|"), inner, fence("|")] },
                    name => {
                        let named = match name {
                            "asin" | "acos" | "atan" => Node::Msup {
                                b: Box::new(Node::Mi { v: name[1..].into() }),
                                e: Box::new(Node::Mrow { c: vec![mo(MINUS), Node::Mn { v: "1".into() }] }),
                            },
                            name => Node::Mi { v: name.into() },
                        };
                        let argument = Node::Mrow { c: vec![fence("("), inner, fence(")")] };
                        Node::Mrow { c: vec![named, mo(APPLY), argument] }
                    }
                }
            }
            Token::Op(_) | Token::Close => return None,
        })
    }
}

/// The expression as a tree, or None when it is not one the keypad's grammar can set with confidence.
pub fn typeset(source: &str) -> Option<Node> {
    let source = js::trim(source);
    if source.is_empty() || js::length(source) > MAX_LENGTH || source.contains('\n') {
        return None;
    }
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens: &tokens, at: 0, deep: 0 };
    let node = parser.sum()?;
    (parser.at == tokens.len()).then_some(node)
}
