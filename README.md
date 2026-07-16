# Vane — what to wear today

Vane looks at your closet, the weather and your mood, and tells you what to
wear. One Rust codebase, three targets: **browser (WASM)**, **Android** and
desktop.

No LLMs. Recommendations come from classical machine learning and transparent
heuristics, all running on-device:

| Component | Technique |
| --- | --- |
| Dominant colours from garment photos | k-means clustering (deterministic Lloyd's algorithm) with a corner-patch background-removal heuristic |
| Category suggestion for new photos | k-nearest-neighbour classifier trained on *your own* labelled wardrobe (hue-histogram feature vectors) |
| Outfit ranking | weighted scoring: warmth budget vs. weather (incl. wind chill), colour-harmony rules (neutral/analogous/complementary/triadic), mood→colour psychology profiles, dress-code fit, wear-history freshness |
| Taste learning | bounded additive updates from 👍/👎 feedback (online learning, perceptron-style) |

Every recommendation ships with a human-readable rationale — you can always
see *why* Vane picked an outfit.

## Structure

```
crates/vane-core   # all the intelligence: pure, deterministic, no I/O, 42 unit tests
app                # Dioxus 0.7 UI (web / Android / desktop) + storage + Open-Meteo client
```

`vane-core` leans on the type system: `Score` is always in `[0,1]`, warmth and
formality are closed enums, temperatures are a `Celsius` newtype, and
`OutfitBase` makes invalid outfits (two bottoms, dress + trousers)
unrepresentable. Recommendation failures are typed
(`NoFootwear` / `NoBase`), so the UI can say exactly what's missing.

## Run it

Install the [Dioxus CLI](https://dioxuslabs.com/learn/0.7/getting_started/):

```bash
cargo install dioxus-cli
```

### Browser

```bash
cd app
dx serve --platform web
```

### Android

Requires the Android SDK + NDK ([setup guide](https://dioxuslabs.com/learn/0.7/guides/mobile/)):

```bash
cd app
dx serve --platform android          # run on a connected device/emulator
dx build --platform android --release  # produce an APK
```

### Desktop

```bash
cd app
dx serve --platform desktop
```

## Releases & updates

Pushing a `vX.Y.Z` tag builds a signed Android APK and the web bundle in CI
and publishes both on a GitHub Release; installed apps show an update banner
when a newer release exists. Signing-key setup, versionCode rules and the
hotfix flow are documented in [RELEASING.md](RELEASING.md).

## Development

```bash
cargo test -p vane-core     # engine, vision, classifier, weather tests
cargo clippy --workspace
```

Weather comes from [Open-Meteo](https://open-meteo.com/) (free, no API key);
it's the only network call the app makes. Wardrobe, wear log, learned
preferences and photo thumbnails persist locally (localStorage on web, a JSON
file in the platform data dir on native).
