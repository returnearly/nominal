#!/bin/sh
set -eu

cd "${APP_BASE_PATH:-/app}"

nominal nominal:ensure-admin --no-interaction

exec nominal
