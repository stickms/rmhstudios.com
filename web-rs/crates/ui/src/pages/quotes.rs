use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Badge, PageLayout};

struct Quote {
    text: &'static str,
    context: &'static str,
    category: &'static str,
}

const CATEGORIES: [&str; 5] =
    ["Life & Wisdom", "Work & Passion", "Design & Innovation", "Creativity", "Technology & People"];

static QUOTES: [Quote; 25] = [
    Quote {
        text: "Stay hungry, stay foolish.",
        context: "Stanford University commencement speech, June 12, 2005",
        category: "Life & Wisdom",
    },
    Quote {
        text: "The only way to do great work is to love what you do. If you haven't found it yet, keep looking. Don't settle.",
        context: "Stanford University commencement speech, June 12, 2005",
        category: "Work & Passion",
    },
    Quote {
        text: "Your time is limited, so don't waste it living someone else's life. Don't be trapped by dogma — which is living with the results of other people's thinking.",
        context: "Stanford University commencement speech, June 12, 2005",
        category: "Life & Wisdom",
    },
    Quote {
        text: "Design is not just what it looks like and feels like. Design is how it works.",
        context: "The New York Times, 2003",
        category: "Design & Innovation",
    },
    Quote {
        text: "Innovation distinguishes between a leader and a follower.",
        context: "Various interviews, 1990s-2000s",
        category: "Design & Innovation",
    },
    Quote {
        text: "Sometimes when you innovate, you make mistakes. It is best to admit them quickly, and get on with improving your other innovations.",
        context: "Interview, 1995",
        category: "Design & Innovation",
    },
    Quote {
        text: "Creativity is just connecting things. When you ask creative people how they did something, they feel a little guilty because they didn't really do it, they just saw something. It seemed obvious to them after a while.",
        context: "Wired interview, February 1996",
        category: "Creativity",
    },
    Quote {
        text: "I'm convinced that about half of what separates the successful entrepreneurs from the non-successful ones is pure perseverance.",
        context: "Interview, 1995",
        category: "Work & Passion",
    },
    Quote {
        text: "Quality is more important than quantity. One home run is much better than two doubles.",
        context: "BusinessWeek interview, 2006",
        category: "Design & Innovation",
    },
    Quote {
        text: "Details matter, it's worth waiting to get it right.",
        context: "Various interviews",
        category: "Design & Innovation",
    },
    Quote {
        text: "Have the courage to follow your heart and intuition. They somehow already know what you truly want to become.",
        context: "Stanford University commencement speech, June 12, 2005",
        category: "Life & Wisdom",
    },
    Quote {
        text: "It's not about pop culture, and it's not about fooling people, and it's not about convincing people that they want something they don't. We figure out what we want.",
        context: "Fortune interview, 2000",
        category: "Design & Innovation",
    },
    Quote {
        text: "The people who are crazy enough to think they can change the world are the ones who do.",
        context: "Apple's 'Think Different' campaign, 1997",
        category: "Life & Wisdom",
    },
    Quote {
        text: "I want to put a ding in the universe.",
        context: "Interview, early Apple days",
        category: "Work & Passion",
    },
    Quote {
        text: "Being the richest man in the cemetery doesn't matter to me. Going to bed at night saying we've done something wonderful — that's what matters to me.",
        context: "Wall Street Journal interview, 1993",
        category: "Life & Wisdom",
    },
    Quote {
        text: "You can't just ask customers what they want and then try to give that to them. By the time you get it built, they'll want something new.",
        context: "Inc. Magazine interview, 1989",
        category: "Design & Innovation",
    },
    Quote {
        text: "My model for business is The Beatles. They were four guys who kept each other's kind of negative tendencies in check. They balanced each other.",
        context: "Interview, 2004",
        category: "Work & Passion",
    },
    Quote {
        text: "Simple can be harder than complex: You have to work hard to get your thinking clean to make it simple. But it's worth it in the end because once you get there, you can move mountains.",
        context: "BusinessWeek interview, 1998",
        category: "Design & Innovation",
    },
    Quote {
        text: "We're here to put a dent in the universe. Otherwise why else even be here?",
        context: "Interview, early Apple days",
        category: "Work & Passion",
    },
    Quote {
        text: "Remembering that you are going to die is the best way I know to avoid the trap of thinking you have something to lose. You are already naked. There is no reason not to follow your heart.",
        context: "Stanford University commencement speech, June 12, 2005",
        category: "Life & Wisdom",
    },
    Quote {
        text: "Technology is nothing. What's important is that you have a faith in people, that they're basically good and smart, and if you give them tools, they'll do wonderful things with them.",
        context: "Rolling Stone interview, 1994",
        category: "Technology & People",
    },
    Quote {
        text: "I think if you do something and it turns out pretty good, then you should go do something else wonderful, not dwell on it for too long. Just figure out what's next.",
        context: "Interview, 1995",
        category: "Work & Passion",
    },
    Quote {
        text: "The most precious resource we all have is time.",
        context: "Various interviews",
        category: "Life & Wisdom",
    },
    Quote {
        text: "One way to remember who you are is to remember who your heroes are.",
        context: "Interview, 1985",
        category: "Life & Wisdom",
    },
    Quote { text: "Why join the navy if you can be a pirate?", context: "Interview, 1982", category: "Work & Passion" },
];

#[component]
fn QuoteCard(quote: &'static Quote) -> impl IntoView {
    view! {
        <div class="py-6">
            <blockquote class="mb-4">
                <p dir="auto" class="text-lg leading-7 text-site-text italic">
                    {"“"}
                    {quote.text}
                    {"”"}
                </p>
            </blockquote>
            <div class="t-meta flex flex-wrap items-center gap-x-3 gap-y-2">
                <span class="inline-flex items-center gap-2">
                    {icon(Icon::Clock, "size-3.5 opacity-60")} {quote.context}
                </span>
                <Badge>{quote.category}</Badge>
            </div>
        </div>
    }
}

#[component]
pub fn QuotesPage() -> impl IntoView {
    let t = use_t("site");
    view! {
        <PageLayout title=t.s("steve-jobs-quotes-title", "Steve Jobs Quotes")>
            <div class="pt-2 pb-12">
                <p class="t-body mb-5 max-w-[34em] text-site-text-muted">
                    {t
                        .s(
                            "quotes-hero-description",
                            "A curated collection of the most memorable words from Steve Jobs — co-founder of Apple, visionary, and one of the most influential thinkers of the modern era.",
                        )}
                </p>
                <div class="mb-6 flex flex-wrap gap-2">
                    {CATEGORIES.iter().map(|cat| view! { <Badge>{*cat}</Badge> }).collect_view()}
                </div>
                <p class="t-meta border-b border-(--lq-rule) pb-3">
                    {t.count("quotes-count", "{{count}} Quote", "{{count}} Quotes", QUOTES.len())}
                </p>
                <div class="divide-y divide-(--lq-rule)">
                    {QUOTES
                        .iter()
                        .map(|quote| {
                            view! {
                                <div>
                                    <QuoteCard quote=quote />
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
                <div class="mt-10 border-t border-(--lq-rule) pt-6">
                    <p class="t-body max-w-[34em] text-site-text-muted">
                        {t
                            .s(
                                "quotes-footer-note",
                                "“Your work is going to fill a large part of your life, and the only way to be truly satisfied is to do what you believe is great work. And the only way to do great work is to love what you do.”",
                            )}
                    </p>
                </div>
            </div>
        </PageLayout>
    }
}
