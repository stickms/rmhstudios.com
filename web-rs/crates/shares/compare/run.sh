#!/usr/bin/env bash
# Compares the feeds, sitemaps and `.well-known` of web-rs/crates/shares with those of the TypeScript route handlers, to
# the byte, on one seeded database. Run it after a change on either side.
#
#   . ~/.rmh/env && bash web-rs/crates/shares/compare/run.sh
#
# DATABASE_URL names a database with the current schema. Only its schema is read: the rows are seeded into a database of
# their own beside it, `rmh_shares`, which is dropped first. ROOT is the checkout with node_modules (this one).
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
root=${ROOT:-$repo}
url=${DATABASE_URL:?a database with the current schema}
own=${url%/*}/rmh_shares
out=$(mktemp -d)
mkdir "$out/ts" "$out/rs" "$out/gen"
cp "$here"/{build,seed,compare}.ts "$repo/scripts/web-rs/shares.ts" "$out/gen/"
tsx() { (cd "$root" && timeout 500 node_modules/.bin/tsx --tsconfig tsconfig.json "$@"); }

psql -q "${url%/*}/postgres" -c 'drop database if exists rmh_shares' -c 'create database rmh_shares'
pg_dump -s "$url" | psql -q "$own" > "$out/schema.log" 2>&1
export DATABASE_URL=$own IOS_APP_ID=' T.app ' ANDROID_PACKAGE_NAME=com.rmh ANDROID_SHA256_FINGERPRINTS='AA, ,BB'
tsx "$out/gen/build.ts" "$out/build.json"
game=$(node -e 'console.log(Object.keys(JSON.parse(require("fs").readFileSync(process.argv[1])).games).sort()[0])' "$out/build.json")
tsx "$out/gen/seed.ts" "$game"

cat > "$out/addresses" <<LIST
/.well-known/apple-app-site-association
/.well-known/assetlinks.json
/blog/rss.xml
/news/rss.xml
/news/stories/story/rss.xml
/news/stories/none/rss.xml
/tag/rust/rss.xml
/tag/RUST/rss.xml
/tag/nothing/rss.xml
/u/alice/rss.xml
/u/noname/rss.xml
/u/banned/rss.xml
/u/leaving/rss.xml
/u/nobody/rss.xml
/c/open/rss.xml
/c/blank/rss.xml
/c/secret/rss.xml
/c/none/rss.xml
/builds/shown/rss.xml
/builds/unlisted/rss.xml
/builds/hidden/rss.xml
/builds/unpublished/rss.xml
/builds/ofbanned/rss.xml
/builds/ofleaving/rss.xml
/games/$game/updates/rss.xml
/games/nope/updates/rss.xml
/sitemap.xml
/sitemaps/pages.xml
/sitemaps/content.xml
/sitemaps/builds.xml
/sitemaps/users.xml
/sitemaps/posts.xml
/sitemaps/community.xml
/sitemaps/homes.xml
/sitemaps/jobs.xml
/sitemaps/medschools.xml
/sitemaps/posts-2.xml
/sitemaps/nope.xml
LIST
tsx "$out/gen/compare.ts" "$out/addresses" "$out/ts" > "$out/ts.log" 2>&1
# shellcheck disable=SC2046
(cd "$repo/web-rs" && cargo run -q -p site-shares --example draw -- "$out/build.json" "$out/rs" $(cat "$out/addresses")) > "$out/rs.log"

# The index is dated with the moment it was made.
undated() { sed 's#<lastmod>[^<]*</lastmod>#<lastmod/>#' "$1"; }
failed=0
while read -r address; do
  name=${address#/}
  name=${name//\//_}
  if [ ! -e "$out/ts/$name" ]; then
    [ ! -e "$out/rs/$name" ] || { echo "ONLY RUST $address"; failed=1; }
  elif [ ! -e "$out/rs/$name" ]; then
    echo "RUST LEAVES $address"
    failed=1
  elif [ "$name" = sitemap.xml ]; then
    cmp -s <(undated "$out/ts/$name") <(undated "$out/rs/$name") || { echo "DIFF $address"; failed=1; }
  else
    cmp -s "$out/ts/$name" "$out/rs/$name" || { echo "DIFF $address"; failed=1; }
  fi
done < "$out/addresses"
echo "$(ls -A "$out/ts" | wc -l) answers of TypeScript compared; everything is in $out"
exit $failed
