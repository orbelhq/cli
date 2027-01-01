# Written by orbel docker, for your server. This file belongs to you now.
FROM dunglas/frankenphp:1-php8.5-trixie

COPY --from=composer:2 /usr/bin/composer /usr/local/bin/composer
RUN install-php-extensions {extensions}

# A copy of the database needs the tools of its own version.
{tools}
RUN ldconfig

WORKDIR /app
COPY . .
RUN chmod -R a+rX . \
    && composer install --no-dev --no-interaction --optimize-autoloader \
    && mkdir --parents backups data \
    && chown www-data backups data /config/caddy /data/caddy

# compose.yaml says how each program shows its health.
HEALTHCHECK NONE

USER www-data
ENTRYPOINT ["frankenphp", "php-cli", "vendor/orbel/framework/bin/console.php"]
CMD ["serve"]
