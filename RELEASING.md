# Releasing, updates and patches

Vane ships two artifacts from one tag: a **web bundle** (evergreen — users
get the new version on next page load wherever it's hosted) and an **Android
APK** (installed — updates only happen if we play by Android's rules).
Everything below exists to keep the APK updatable forever.

## TL;DR: cutting a release

```bash
# 1. Bump the version (single source of truth: [workspace.package] in Cargo.toml)
sed -i 's/^version = ".*"/version = "0.2.0"/' Cargo.toml

# 2. Commit, tag, push
git commit -am "Release v0.2.0"
git tag v0.2.0
git push origin main v0.2.0
```

The `Release` workflow then: verifies tag == crate version → runs the test
suite → builds the signed APK and the web bundle → publishes both on a
GitHub Release. Installed apps show an update banner on next launch
(they compare their built-in version against the latest release tag).

## One-time setup: the Android signing key

Android identifies an app by its **signature**. An update installs only if
it is signed with the *same key* as the version already on the device — a
different key means every user must uninstall (losing local data) and
reinstall. So:

1. Generate the keystore **once**:

   ```bash
   keytool -genkeypair -keystore vane-release.jks -alias vane \
     -keyalg RSA -keysize 4096 -validity 10000 \
     -dname "CN=Vane"
   ```

2. Store it in the repo's Actions secrets:

   | Secret | Value |
   | --- | --- |
   | `ANDROID_KEYSTORE_B64` | `base64 -w0 vane-release.jks` |
   | `ANDROID_KEYSTORE_PASSWORD` | the keystore password |
   | `ANDROID_KEY_ALIAS` | `vane` |
   | `ANDROID_KEY_PASSWORD` | the key password |

3. **Back the keystore up somewhere durable and private** (password
   manager, offline copy). It cannot be rotated or regenerated: losing it
   permanently orphans every existing install; leaking it lets anyone
   impersonate the app. Never commit it.

Without the secrets the workflow still builds an APK using a throwaway key
(so forks and dry runs work) and prints a warning — that APK installs fine
but can never update a real install.

## Version discipline

- **`versionName`** (human-readable) comes from `Cargo.toml` via the tag.
  CI fails the release if tag and crate version disagree.
- **`versionCode`** (what Android actually compares) is derived from the
  tag: `MAJOR * 1_000_000 + MINOR * 1_000 + PATCH`. It is strictly
  monotonic as long as versions only go up, and Android will refuse
  downgrades. Consequences:
  - minor and patch must stay below 1000 (fine),
  - never re-tag a version with different code — delete + re-tag of the
    *same* version is fine (same code, Android treats it as a reinstall),
    but going backwards is not,
  - the Dioxus CLI hardcodes `versionCode = 1` in its generated Gradle
    project; the release workflow stamps the real code and re-assembles.
    If a dioxus-cli upgrade changes that template, the stamp step fails
    loudly (grep guard) rather than silently shipping code 1.

## How updates reach users

| Target | Delivery | Latency |
| --- | --- | --- |
| Web | Redeploy the `vane-web-*.zip` from the release (any static host: GitHub Pages, Netlify, a nginx dir). Stateless bundle, no server. | Next page load |
| Android | In-app banner (checks the GitHub Releases API once per launch, compares semver, links to the release page). User downloads and installs over the top; app data survives because the signature matches. | Next app launch |
| Desktop | Same banner as Android. | Next app launch |

The update check is deliberately *pull + manual*: no silent downloads, no
self-patching binaries. `app/src/update.rs` rejects anything that isn't a
plain `vX.Y.Z` tag, so a malformed or pre-release tag can never trick an
installed app into announcing an update.

## Patch / hotfix flow

**Normal case** (main is releasable): fix on `main`, bump PATCH, tag. Done —
that is the entire process, and it should be the common one.

**Hotfix case** (main carries unreleased, unfinished work): branch from the
last release tag, cherry-pick the fix, release from the branch:

```bash
git checkout -b release/v0.2 v0.2.3
git cherry-pick <fix-sha>
sed -i 's/^version = ".*"/version = "0.2.4"/' Cargo.toml
git commit -am "Release v0.2.4"
git tag v0.2.4
git push origin release/v0.2 v0.2.4
```

The tag workflow doesn't care which branch a tag points at; the verify job
keeps the version honest either way. Merge or delete the branch afterwards —
tags, not branches, are the release record.

## User data across updates (the other half of "patch safety")

All user state (wardrobe, wear log, learned preferences, thumbnails)
persists as one JSON document under the key `vane-state-v1`
(`app/src/platform.rs`). Loading falls back to a fresh state if
deserialization fails — which means **a careless schema change silently
wipes the user's closet**. Rules:

- *Adding* fields to persisted types: always with `#[serde(default)]` (or
  an `Option`), so old documents still parse. This covers most changes.
- *Removing/renaming* fields: serde ignores unknown fields on read, so
  removals are safe; renames need `#[serde(alias = "old_name")]`.
- *Incompatible* changes (type changes, semantic changes): bump the storage
  key to `vane-state-v2` and write a load-time migration from `-v1` —
  never let the fallback-to-default path be the migration.
- `vane-core` types are `#[derive(Serialize, Deserialize)]` and part of
  this contract; the serde round-trip tests in core are the first line of
  defence.

## Supported Android ABI

The release APK targets `aarch64` (arm64-v8a) — every mainstream Android
phone since ~2017. Add `armv7-linux-androideabi` to the workflow's rust
targets and `dx`'s build if 32-bit support ever matters.
