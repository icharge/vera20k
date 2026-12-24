#!/usr/bin/env bash
# Builds one platform of YuriNET's VERA20K on this computer and adds it to the release the
# "YuriNET VERA20K release" workflow publishes (.github/workflows/yurinet-vera20k-release.yml):
# the same package, ZIP and manifest, uploaded to release vera20k-v<version> in
# icharge/yurinet-release, with its manifest also on the `vera20k` release the launcher reads
# (through https://thaira2.com/download/vera20k/<file>, which our website redirects there).
# Meant for a platform the workflow left out or could not build (its `platforms` input), such as
# Apple Silicon on an M-series Mac.
#
#   FEATURES=wasm-net .github/release/yurinet-local-build.sh <version> [platform] [--no-upload]
#
# FEATURES must be what the workflow's `features` input was (wasm-net: to meet browser players);
# another set is another multiplayer build, which the other platforms' players cannot join.
# platform defaults to this computer's (macos-arm64, macos-x64 or linux-x64). Run it from a
# clean checkout of the commit the workflow built (normally yurinet/launch), so the manifest's
# source link is right. Needs: Rust (rustup), zip, python3, and gh signed in with write access
# to icharge/yurinet-release. Third-party notices come from cargo-about when installed, else from
# the newest workflow run's artifact.
set -euo pipefail

VERSION="${1:?usage: yurinet-local-build.sh <version> [platform] [--no-upload]}"
PLATFORM="${2:-}"
UPLOAD=1
for arg in "$@"; do [ "$arg" = --no-upload ] && UPLOAD=0; done
[ "$PLATFORM" = --no-upload ] && PLATFORM=""
RELEASE_REPO="${RELEASE_REPO:-icharge/yurinet-release}"
SOURCE_REPO="${SOURCE_REPO:-icharge/vera20k}"

[[ "$VERSION" =~ ^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$ ]] || { echo "bad version: $VERSION"; exit 1; }
if [ -z "$PLATFORM" ]; then
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) PLATFORM=macos-arm64 ;;
    Darwin-x86_64) PLATFORM=macos-x64 ;;
    Linux-x86_64) PLATFORM=linux-x64 ;;
    *) echo "pass the platform: macos-arm64, macos-x64 or linux-x64"; exit 2 ;;
  esac
fi
case "$PLATFORM" in
  macos-arm64) TARGET=aarch64-apple-darwin ;;
  macos-x64) TARGET=x86_64-apple-darwin ;;
  linux-x64) TARGET=x86_64-unknown-linux-gnu ;;
  *) echo "this script builds macos-arm64, macos-x64 or linux-x64 (Windows: use the workflow)"; exit 2 ;;
esac

cd "$(git rev-parse --show-toplevel)"
SHA="$(git rev-parse HEAD)"
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "the checkout has uncommitted changes: build from the commit as pushed"; exit 1
fi
echo "Building $PLATFORM ($TARGET) at $SHA, version $VERSION"

rustup target add "$TARGET"
export MACOSX_DEPLOYMENT_TARGET=11.0
extra=()
if [ -n "${FEATURES:-}" ]; then extra=(--features "$FEATURES"); fi
VERA20K_LANGUAGE_FOLDER=1 cargo build --locked --profile shipping --target "$TARGET" \
  --no-default-features ${extra[@]+"${extra[@]}"} -p vera20k --bin vera20k

work="dist/yurinet-local"
rm -rf "$work" && mkdir -p "$work/out"
notices="$work/THIRD_PARTY_LICENSES.html"
if command -v cargo-about > /dev/null; then
  cargo about generate --locked --fail -c .github/release/about.toml -o "$notices" .github/release/about.hbs
else
  run="$(gh run list -R "$SOURCE_REPO" --workflow yurinet-vera20k-release.yml -L 1 --json databaseId --jq '.[0].databaseId')"
  gh run download "$run" -R "$SOURCE_REPO" -n third-party-licenses -D "$work"
fi

dir="$work/package"
mkdir -p "$dir/Maps" "$dir/Terrain"
cp "target/$TARGET/shipping/vera20k" VERA.INI.example LICENSE-GPL LEGAL.md "$notices" "$dir/"
cp -R LICENSES "$dir/"
cp data/Maps/Arctic_Circle_16_Ice_Passages.map "$dir/Maps/"
cp data/Terrain/vera_ice.mix data/Terrain/vera_ice_tiles.ini "$dir/Terrain/"
bash .github/release/languages.sh "$dir"
{
  echo "YuriNET build of VERA20K, version $VERSION"
  echo "Changed from VERA20K (https://github.com/YuriPlanet/vera20k); not an official VERA20K build."
  echo "Source: https://github.com/$SOURCE_REPO/tree/$SHA (GPLv3, see LICENSE-GPL and LEGAL.md)."
  echo "Installed and updated by the YuriNET Launcher."
} > "$dir/README.txt"
chmod 755 "$dir/vera20k"
if [ "$(uname -s)" = Darwin ]; then codesign --force --sign - "$dir/vera20k"; fi

zip="yurinet-vera20k-$PLATFORM-$VERSION.zip"
(cd "$dir" && zip -r -X -q "../out/$zip" *)
size=$(wc -c < "$work/out/$zip" | tr -d ' ')
if command -v sha256sum > /dev/null; then sha=$(sha256sum "$work/out/$zip" | cut -d' ' -f1);
else sha=$(shasum -a 256 "$work/out/$zip" | cut -d' ' -f1); fi
manifest="$work/out/yurinet-vera20k-$PLATFORM.json"
python3 - "$PLATFORM" "$VERSION" "$SHA" "$zip" "$size" "$sha" "$SOURCE_REPO" "$RELEASE_REPO" > "$manifest" <<'PYTHON'
import json, sys
platform, version, commit, zip_name, size, sha, repo, release_repo = sys.argv[1:]
url = f"https://github.com/{release_repo}/releases/download/vera20k-v{version}/{zip_name}"
print(json.dumps({
    "format": 1, "engine": "vera20k", "platform": platform, "version": version,
    "commit": commit, "source": f"https://github.com/{repo}/tree/{commit}",
    "zip": {"url": url, "size": int(size), "sha256": sha},
}, indent=2))
PYTHON
cat "$manifest"

if [ "$UPLOAD" = 0 ]; then
  echo "Not uploaded (--no-upload): $work/out"; exit 0
fi
tag="vera20k-v$VERSION"
if gh release view "$tag" --repo "$RELEASE_REPO" > /dev/null 2>&1; then
  gh release upload "$tag" "$work/out/$zip" "$manifest" --repo "$RELEASE_REPO" --clobber
else
  gh release create "$tag" "$work/out/$zip" "$manifest" --repo "$RELEASE_REPO" --latest=false \
    --title "YuriNET build $VERSION (VERA20K engine)" \
    --notes "YuriNET's build of VERA20K for the YuriNET Launcher."
fi
if ! gh release view vera20k --repo "$RELEASE_REPO" > /dev/null 2>&1; then
  gh release create vera20k --repo "$RELEASE_REPO" --latest=false \
    --title "YuriNET build of VERA20K: newest" \
    --notes "The YuriNET Launcher reads the newest VERA20K build's manifests here. Builds: the vera20k-v* releases."
fi
gh release upload vera20k "$manifest" --repo "$RELEASE_REPO" --clobber
echo "Published $PLATFORM $VERSION to $RELEASE_REPO"
