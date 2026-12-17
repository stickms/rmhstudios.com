# Rebar & Rutabaga: where the facts come from

The maximalist redesign (`docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md`) adds information to
every page. Facts about the real world (transit, history, the sky, the calendar, botany, museum objects) are true and
sourced here, one section per page. Facts internal to the fictional restaurant (its suppliers' anecdotes, its rooms'
acoustics, why a house rule exists) are invented to match `lib/rebar-rutabaga/*` and are marked as house facts.

Time-dependent facts (sunset, moon phase, name day, "on the pass now") are computed from the date in code; the code
names its method and source.

One file per page under `sources/` (`sources/home.md`, `sources/visit.md`, ...), so pages rebuilt side by side never
edit the same file. Each line names the fact as it appears on the page, then its source (a link, and the date read).
