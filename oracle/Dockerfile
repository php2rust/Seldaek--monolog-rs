# The PHP oracle: the PHP version recorded vectors and parity manifests come
# from. Recording and comparison only; never deployed. Monolog needs no
# extension beyond those of the official image (json, mbstring).
FROM php:8.4.27-cli-bookworm

# /work is this repository (read-only); recorders load the packages from
# /work/upstream/<package> (scripts/fetch-upstream.sh).
WORKDIR /work
ENTRYPOINT ["php", "-d", "display_errors=stderr"]
