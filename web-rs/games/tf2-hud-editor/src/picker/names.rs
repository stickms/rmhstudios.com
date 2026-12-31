//! What the scheme has, in the order its lists show. It is made once for a scheme: each is hundreds of names long.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use kit::{Html, html};
use tf2_hud::js::compare;
use tf2_hud::scheme::{Scheme, SchemeColor};

/// More would only slow the browser's own list down.
const MOST_OPTIONS: usize = 400;

pub struct Names {
    scheme: Rc<Scheme>,
    colors: OnceCell<Vec<SchemeColor>>,
    base: OnceCell<Vec<SchemeColor>>,
    fonts: OnceCell<Vec<String>>,
    borders: OnceCell<Vec<String>>,
    options: OnceCell<String>,
}

thread_local! {
    static LAST: RefCell<Option<Rc<Names>>> = const { RefCell::new(None) };
}

pub fn names(scheme: &Rc<Scheme>) -> Rc<Names> {
    LAST.with_borrow_mut(|last| {
        if let Some(had) = last.as_ref().filter(|had| Rc::ptr_eq(&had.scheme, scheme)) {
            return Rc::clone(had);
        }
        let new = Rc::new(Names {
            scheme: Rc::clone(scheme),
            colors: OnceCell::new(),
            base: OnceCell::new(),
            fonts: OnceCell::new(),
            borders: OnceCell::new(),
            options: OnceCell::new(),
        });
        *last = Some(Rc::clone(&new));
        new
    })
}

fn sorted<'a>(all: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = all.map(str::to_owned).collect();
    kit::js::sort_by(&mut out, |a, b| compare(a, b, false));
    out
}

impl Names {
    pub fn colors(&self) -> &[SchemeColor] {
        self.colors.get_or_init(|| self.scheme.list_colors(false))
    }
    /// Its `BaseSettings`, not all of which are colours.
    pub fn base(&self) -> &[SchemeColor] {
        self.base.get_or_init(|| self.scheme.list_colors(true))
    }
    pub fn fonts(&self) -> &[String] {
        self.fonts.get_or_init(|| sorted(self.scheme.font_names.iter().map(|(_, name)| name.as_str())))
    }
    pub fn borders(&self) -> &[String] {
        self.borders.get_or_init(|| sorted(self.scheme.borders.iter().map(|(name, _)| name)))
    }
    pub(super) fn options(&self) -> Html {
        let made = self.options.get_or_init(|| {
            html! { @for (name, _) in self.scheme.colors.iter().take(MOST_OPTIONS) { option value=(name) {} } }
                .into_string()
        });
        Html::from_already_escaped(made.clone())
    }
}
