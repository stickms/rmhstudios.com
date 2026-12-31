# Left of `claude/port-g-tube`: RMHType and RMHTube

- RMHTube: the pop-out window with video and chat (Document Picture-in-Picture) is missing; Rust opens the video alone.
- RMHTube: Vimeo has never been seen playing (it plays on neither side on the test machine).
- RMHTube: Twitch has never been seen playing (it plays on neither side on the test machine).
- RMHTube: the watch room has not been tried on a phone.
- RMHTube: the Arabic text of the watch room has not been looked at.
- RMHTube: `rust-games.mjs` passes in Chromium; it has not been run in Firefox since the room was turned on.
- RMHTube: run with a member the hub still has in a room, `rust-games.mjs` is sent to the room and fails its page checks.
- RMHType: after the kit of `claude/port-wave` took over, its pages open in Chromium; its `e2e.mjs` cases have not run, and not every lesson address was opened.
- RMHType and RMHTube: not opened in Firefox since that merge.
- The Rust hub is the default: not tried in the built image, with a TLS database or Redis (it refuses to start) or REALTIME_REDIS_ADAPTER=1 (likewise), behind Apache, or under load.
