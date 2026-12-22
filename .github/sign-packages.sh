set -euo pipefail
packages=$1
key_file=$2

sudo apt-get update
sudo apt-get install -y --no-install-recommends minisign

key="$RUNNER_TEMP/update.key"
trap 'rm -f "$key"' EXIT
(umask 077 && printf '%s\n' "$UPDATE_SIGNING_KEY" > "$key")
public=$(sed -n 's/^pub const UPDATE_PUBLIC_KEY: &str = "\(.*\)";$/\1/p' "$key_file")
shopt -s nullglob
for package in "$packages"/*.zip "$packages"/*.tar.gz; do
  name=$(basename "$package")
  printf '%s\n' "$UPDATE_SIGNING_PASSWORD" | minisign -S -s "$key" -t "$name" -x "$package.minisig" -m "$package"
  test "$(minisign -V -Q -P "$public" -x "$package.minisig" -m "$package")" = "$name"
done
