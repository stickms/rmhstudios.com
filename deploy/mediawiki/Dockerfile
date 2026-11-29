# MediaWiki for wiki.rmhstudios.com (docs/wiki.md).
#
# The official image plus what this site needs:
#   - PHP's `pgsql` extension: the wiki lives in the site's Postgres database
#     (schema `mediawiki`), and the stock image ships the MySQL driver only;
#   - Wikipedia's short URLs (/wiki/Page_title) in Apache;
#   - a small Apache: a handful of workers, so the wiki holds at most that many
#     database connections (scripts/db-connection-budget.mjs counts them);
#   - this site's LocalSettings.php, the RMHStudiosLogin extension (sign in with
#     rmhstudios.com), RMHStudiosAssist ("Edit with AI"), RMHStudiosOpenGraph
#     (link previews), the starter pages,
#     and the startup script.
#
# No secret is baked in: the database URL and the auth secret come from the
# environment at run time, so the image is safe to build anywhere. Built on the
# VPS by `docker compose --profile wiki up -d --build mediawiki`; it is not part
# of the CI image build, because the wiki is opt-in.
#
# Pinned to the 1.43 long-term-support line AND to one point release. The floating `mediawiki:1.43` tag moved to
# 1.43.12 on 2026-11-26, and that image ships wikimedia/parsoid 0.20.11 while its core requires 0.20.12: update.php
# stops with "your composer.lock file is not up to date", the container exits and restarts forever, and the wiki is
# down (deploy.sh's `build --pull` picked it up on the next deploy). 1.43.11 is the release that was running.
# To move to a newer 1.43.x (or the next LTS), change this line deliberately and check that the wiki turns healthy
# after the deploy: the startup script runs update.php on the new version.
FROM mediawiki:1.43.11

RUN set -eux; \
    savedAptMark="$(apt-mark showmanual)"; \
    apt-get update; \
    apt-get install -y --no-install-recommends libpq-dev; \
    docker-php-ext-install -j "$(nproc)" pgsql; \
    # Keep the client library, drop the headers and the build tools.
    apt-mark auto '.*' > /dev/null; \
    apt-mark manual $savedAptMark; \
    ldd "$(php -r 'echo ini_get("extension_dir");')"/pgsql.so \
      | awk '/=>/ { so = $(NF-1); if (index(so, "/usr/local/") == 1) next; gsub("^/(usr/)?", "", so); print so }' \
      | sort -u | xargs -r dpkg-query --search | cut -d: -f1 | sort -u | xargs -rt apt-mark manual; \
    apt-get purge -y --auto-remove -o APT::AutoRemove::RecommendsImportant=false; \
    rm -rf /var/lib/apt/lists/*; \
    php -m | grep -qx pgsql

# /wiki/Page_title is index.php with the title as path info ($wgArticlePath).
# Eight workers at most: each one is at most one database connection.
RUN printf '%s\n' \
      'ServerName localhost' \
      'Alias /wiki /var/www/html/index.php' \
      '# The installer and the upgrader are run from the shell (bootstrap.sh), never the web.' \
      'RedirectMatch 404 ^/mw-config(/|$)' \
      > /etc/apache2/conf-available/mediawiki.conf \
 && a2enconf mediawiki \
 && printf '%s\n' \
      '<IfModule mpm_prefork_module>' \
      '    StartServers 2' \
      '    MinSpareServers 2' \
      '    MaxSpareServers 4' \
      '    MaxRequestWorkers 8' \
      '    MaxConnectionsPerChild 1000' \
      '</IfModule>' \
      > /etc/apache2/mods-available/mpm_prefork.conf

COPY env.php /usr/local/lib/rmhstudios/env.php
COPY LocalSettings.php /var/www/html/LocalSettings.php
COPY extensions/RMHStudiosLogin /var/www/html/extensions/RMHStudiosLogin
COPY extensions/RMHStudiosAssist /var/www/html/extensions/RMHStudiosAssist
COPY extensions/RMHStudiosOpenGraph /var/www/html/extensions/RMHStudiosOpenGraph
COPY pages /usr/local/share/rmhstudios-wiki/pages
COPY Sidebar.wiki /usr/local/share/rmhstudios-wiki/Sidebar.wiki
COPY bootstrap.sh /usr/local/bin/wiki-bootstrap
RUN chmod -R a+rX /usr/local/lib/rmhstudios /usr/local/share/rmhstudios-wiki \
      /var/www/html/LocalSettings.php /var/www/html/extensions/RMHStudiosLogin \
      /var/www/html/extensions/RMHStudiosAssist /var/www/html/extensions/RMHStudiosOpenGraph \
 && chmod 0755 /usr/local/bin/wiki-bootstrap

# Bring the database up to date, then serve. A failed bootstrap stops the
# container rather than serving a wiki that cannot reach its tables.
CMD ["sh", "-c", "wiki-bootstrap && exec docker-php-entrypoint apache2-foreground"]
