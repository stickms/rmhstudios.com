# Basic Pitch model

`model.json` and `group1-shard1of1.bin` are the note-transcription model shipped inside `@spotify/basic-pitch` (Apache
2.0, Spotify), at the version in `VERSION`. `lib/rmhmusic/audio/transcribe.ts` loads it from here, so the browser fetches
it from this origin (the site's CSP allows no third-party host) and the transcription runs on the member's device.
`lib/rmhmusic/audio/__tests__/model-version.test.ts` fails when the package moves without a refresh:

    cp node_modules/@spotify/basic-pitch/model/{model.json,group1-shard1of1.bin} public/vendor/basic-pitch/ && echo <version> > public/vendor/basic-pitch/VERSION
