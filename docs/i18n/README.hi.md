<!-- LANGUAGE_SWITCHER -->
[English](../../README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | [Español](README.es.md) | **हिन्दी**
<!-- /LANGUAGE_SWITCHER -->

# KDE Plasma 6 के लिए AI Usage Monitor

KDE Plasma 6 का एक panel widget, जो AI coding tools की usage limits दिखाता है: आपने 5 घंटे की session window और 7 दिन की weekly window का कितना हिस्सा इस्तेमाल किया है, और हर एक के reset होने में कितना समय बाकी है।

यह प्रोजेक्ट Code Zeno के [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor) का KDE Plasma पोर्ट है, जो Windows taskbar का एक widget है। मूल widget का रूप (उसकी default classic theme) और usage polling के नियम KDE Plasma 6 वातावरण के अनुसार ढाले गए हैं।

| Dark panel | Light panel |
|---|---|
| ![Widget on a dark panel](../images/panel-dark.png) | ![Widget on a light panel](../images/panel-light.png) |

- समर्थित: **Claude Code** और **Codex**। settings में हर एक को चालू या बंद करें; दोनों चालू होने पर वे साथ-साथ दिखते हैं।

## Features

- **Panel:** हर enabled provider के लिए 10-segment bars की दो पंक्तियाँ (`5h`, `7d`), हर bar के दाईं ओर usage प्रतिशत और reset तक का समय (`40% 2h`, `6% 3d`) के साथ, और मूल tray icon जैसा एक number badge। हर bar पर एक खड़ी dotted line दिखाती है कि limit को पूरी अवधि में बराबर बाँटने पर अब तक कितना इस्तेमाल किया जा सकता था: usage line के बाईं ओर हो तो गति ठीक है, दाईं ओर हो तो आप तेज़ी से इस्तेमाल कर रहे हैं। Claude Code के लिए Fable की weekly limit एक अलग छोटे column में दिखती है। usage के 50%, 70%, 85% और 95% तक पहुँचने पर badge का रंग नारंगी से amber और फिर लाल हो जाता है।
- **कई providers:** मूल ऐप की तरह हर provider का अपना block होता है, जो अगल-बगल रखे जाते हैं, और bars घटकर `ceil(10 / providers की संख्या)` segments के रह जाते हैं।
- **Tooltip:** हर provider की एक सारांश पंक्ति, जैसे `Claude Code 5h: 40.0% (1h 23m) | 7d: 6.0% (4d 15h)`।
- Codex हर window की लंबाई खुद बताता है; जो window 7 दिन की नहीं है (जैसे free plan की 30 दिन की window), उस पर उसकी असली लंबाई लिखी जाती है, जैसे `30d`।
- **Popup (left click):** हर provider का विवरण: session, weekly और per-model limits, extra credits, reset के समय, आखिरी update का समय, errors और cooldown सूचनाएँ, और provider का usage page खोलने वाला बटन।
- **Context menu (right click):** अभी refresh करें, किसी provider का usage page खोलें, हर 1/5/15/60 मिनट पर update करें, और इस्तेमाल हुए usage की जगह बचा हुआ usage दिखाएँ।
- Horizontal और vertical दोनों panels पर काम करता है, Plasma की light और dark themes का पालन करता है, और कोई telemetry नहीं है।

## यह कैसे काम करता है

| हिस्सा | स्थान | भूमिका |
|---|---|---|
| backend | `backend/` (Rust) → `~/.local/bin/ai-usage-backend` | हर provider का local sign-in पढ़ता है, उसकी usage API को call करता है और JSON की एक पंक्ति print करता है |
| applet | `package/` (QML) → `io.github.kimhongsu.aiusagemonitor` | एक timer पर backend चलाता है और panel widget बनाता है |

Provider-विशिष्ट code केवल provider adaptors में रहता है (`backend/src/providers/<id>/` और `package/contents/code/format.js` में `PROVIDERS` table)। डिज़ाइन और naming के नियम [`docs/DESIGN.md`](../DESIGN.md) में हैं।

## आवश्यकताएँ

- KDE Plasma 6.0 या उससे नया (Wayland या X11), `kpackagetool6` के साथ
- एक Rust toolchain (`cargo`); [rustup](https://rustup.rs) की सलाह दी जाती है। `install.sh` सबसे पहले `~/.cargo/bin/cargo` खोजता है।
- Claude Code के लिए: Claude Code में sign in होना चाहिए (`~/.claude/.credentials.json`, या `CLAUDE_CONFIG_DIR` में तय की गई directory)। token की अवधि समाप्त होने पर backend `claude -p .` चलाता है ताकि Claude Code अपना token खुद refresh करे, जैसा मूल ऐप करता है, इसलिए `claude` आपके `PATH` में होना चाहिए।
- Codex के लिए: Codex CLI में ChatGPT account से sign in होना चाहिए (`~/.codex/auth.json`, या `CODEX_HOME` में तय की गई directory)। API key login की कोई usage limit नहीं होती जिसे दिखाया जा सके। backend इस file को केवल पढ़ता है; login की अवधि समाप्त होने पर एक बार `codex` चलाएँ ताकि वह खुद login नवीनीकृत कर ले।

## इंस्टॉलेशन

```bash
git clone https://github.com/kimhongsu/ai-usage-monitor.git
cd ai-usage-monitor
scripts/install.sh
```

`install.sh` ये काम करता है:

1. `cargo build --release` से backend बनाता है।
2. उसे `~/.local/bin/ai-usage-backend` के रूप में install करता है।
3. `kpackagetool6 --type Plasma/Applet` से applet install करता है, या यदि वह पहले से installed है तो उसे upgrade करता है।

backend को दोबारा build किए बिना केवल applet को update करने के लिए `scripts/install.sh --no-build` का उपयोग करें। यदि upgrade के बाद panel नया QML नहीं उठाता, तो Plasma को restart करें:

```bash
systemctl --user restart plasma-plasmashell
```

### Release से install करना (Rust की ज़रूरत नहीं)

[Releases](https://github.com/kimhongsu/ai-usage-monitor/releases) page से `ai-usage-backend-x86_64-linux` और `io.github.kimhongsu.aiusagemonitor.plasmoid` download करें, फिर चलाएँ:

```bash
install -Dm755 ai-usage-backend-x86_64-linux ~/.local/bin/ai-usage-backend
kpackagetool6 --type Plasma/Applet --install io.github.kimhongsu.aiusagemonitor.plasmoid
```

backend binary statically linked है, इसलिए यह किसी भी x86_64 Linux पर चलता है। पहले से installed applet को update करने के लिए `--install` की जगह `--upgrade` इस्तेमाल करें।

## Panel में widget जोड़ना

1. Panel पर right-click करें और **Add or Manage Widgets…** (widgets जोड़ें या प्रबंधित करें) चुनें।
2. `AI Usage Monitor` खोजें और उसे panel पर drag करें।

## Settings

widget पर right-click करें और **Configure AI Usage Monitor…** चुनें।

| Setting | Default | विवरण |
|---|---|---|
| Providers | Claude Code | दिखाए जाने वाले providers (Claude Code, Codex), उसी क्रम में जिसमें उन्हें चालू किया गया। कम से कम एक चालू रहना चाहिए: आख़िरी चुना हुआ checkbox हटाया नहीं जा सकता |
| Update frequency | 15 minutes | 1 से 60 मिनट, 1-मिनट के चरणों में (मूल ऐप जैसा) |
| Usage direction | Used | `Used` जो इस्तेमाल हो चुका है वह दिखाता है; `Remaining` जो बचा है वह दिखाता है |
| Show usage badge | On | number badge दिखाता है |
| Show divider | On | widget के बाईं ओर divider दिखाता है |
| Show Claude Fable usage separately | On | panel में Claude Fable की weekly limit को अलग column में दिखाता है |
| Backend path | Empty | खाली होने का मतलब `$HOME/.local/bin/ai-usage-backend`। `~/` से शुरू होने वाले paths भी काम करते हैं |

## छोटे update intervals और Retry-After

आप हर मिनट तक update कर सकते हैं। backend मूल ऐप के नियमों का पालन करता है ताकि usage API पर बार-बार अनावश्यक requests न जाएँ:

- जब usage API `429` लौटाती है, तो backend `Retry-After` समय तक (अधिकतम 15 मिनट, header न होने पर 60 सेकंड) उस provider को requests भेजना रोक देता है। `5xx` उत्तर केवल तभी requests रोकता है जब उसके साथ `Retry-After` header हो। सफल उत्तर मिलने पर यह pause समाप्त हो जाता है।
- pause के दौरान backend कोई request नहीं भेजता और आखिरी अच्छा data stale (पुराना) चिह्नित करके लौटाता है। popup अगली request से पहले बचा हुआ समय दिखाता है।
- **Refresh now** pause के दौरान मिनट में अधिकतम एक बार कोशिश करता है। असफल कोशिश pause की समाप्ति का समय नहीं बदलती।
- state हर provider के लिए `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/` में सहेजी जाती है, इसलिए pause Plasma के restart के बाद भी बना रहता है।

usage API प्रति account requests को सीमित करती है। यदि अन्य tools या widgets उसी account को poll करते हैं, तो वे यह सीमा साझा करते हैं, और `429` उत्तर आने की संभावना बढ़ जाती है।

## Troubleshooting

यदि widget में error दिखे, तो backend को terminal में चलाएँ। Diagnostic logs stderr पर जाते हैं, और tokens कभी print नहीं किए जाते।

```bash
~/.local/bin/ai-usage-backend poll --verbose
```

| लक्षण | क्या जाँचें |
|---|---|
| `Backend not found` | `scripts/install.sh` चलाएँ, या settings में backend path जाँचें |
| `Claude Code credentials not found` या कोई authentication error | terminal में `claude` चलाएँ और `/login` से sign in करें |
| `No Codex ChatGPT login found` या `Codex login expired` | terminal में `codex` चलाएँ (फिर से sign in के लिए `codex login`) |
| `Usage API rate limited` | Retry-After pause सक्रिय है। समाप्त होने पर widget अपने आप फिर कोशिश करता है |
| `Network error` | अपना connection जाँचें। आखिरी data stale चिह्नित होकर दिखता रहता है |
| बदलाव दिखाई नहीं देते | `systemctl --user restart plasma-plasmashell` |

Plasma का अपना log: `journalctl --user -f -t plasmashell`।

## Uninstall करना

```bash
scripts/install.sh --uninstall
```

यह applet और `~/.local/bin/ai-usage-backend` को हटा देता है। `~/.local/state/ai-usage-monitor/` में cached state रखी रहती है; यदि अब उसकी ज़रूरत नहीं है तो उसे खुद हटा दें।

## Development

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

नया provider जोड़ने के लिए `backend/src/providers/<id>/` में एक adaptor जोड़ें, उसे `backend/src/providers/mod.rs` में register करें, और `package/contents/code/format.js` की `PROVIDERS` table में एक entry जोड़ें। देखें [`docs/DESIGN.md`](../DESIGN.md)।

### Release बनाना

`scripts/release.sh` `main` से GitHub release build और publish करता है:

```bash
rustup target add x86_64-unknown-linux-musl   # once
scripts/release.sh 0.3.0 --dry-run            # build and package only, nothing is changed
scripts/release.sh 0.3.0                      # publish v0.3.0
```

यह `backend/Cargo.toml`, `backend/Cargo.lock` और `package/metadata.json` में version बदलता है, backend tests चलाता है, `x86_64-unknown-linux-musl` के लिए statically linked backend build करता है (ring का C code `clang` से compile होता है), और backend, `.plasmoid` package, `SHA256SUMS` और release notes को `dist/v<version>/` में रखता है। आपकी पुष्टि के बाद यह `release: <version>` commit करता है, `main` और `v<version>` tag push करता है, इन files के साथ release बनाता है और upload हुई files को `SHA256SUMS` से जाँचता है।

- यह तभी आगे बढ़ता है जब working tree साफ़ हो, `main` और `origin/main` एक जैसे हों, tag पहले से मौजूद न हो और `gh` में sign in हो।
- अगर commit से पहले कुछ fail हो, या आप पुष्टि में ना कहें, तो version files पहले जैसी कर दी जाती हैं।
- Notes में पिछले tag के बाद के commit subjects होते हैं। अपने notes के लिए `--notes FILE` और सवाल छोड़ने के लिए `--yes` इस्तेमाल करें।

## Credits और license

- मूल प्रोजेक्ट: [CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor), Copyright (C) 2026 Code Zeno Pty Ltd, MIT License।
- यह पोर्ट भी MIT License के अंतर्गत जारी किया गया है। मूल copyright सूचना सहित पूरे पाठ के लिए [`LICENSE`](../../LICENSE) देखें।
- यह एक अनौपचारिक पोर्ट है। इसका Code Zeno या Anthropic से कोई संबंध नहीं है, और न ही उनका समर्थन प्राप्त है।
