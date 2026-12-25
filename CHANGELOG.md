# Changelog

## [0.16.0](https://github.com/nimble-123/macos-hud/compare/v0.15.0...v0.16.0) (2026-12-25)


### Neue Funktionen

* **app:** add the app to the Applications folder on first start ([#213](https://github.com/nimble-123/macos-hud/issues/213)) ([aed7015](https://github.com/nimble-123/macos-hud/commit/aed7015c634c4e9e7f7563581386373526399466)), refs [#212](https://github.com/nimble-123/macos-hud/issues/212)
* **app:** show date and count of a day in the activity calendars ([#215](https://github.com/nimble-123/macos-hud/issues/215)) ([1c353e7](https://github.com/nimble-123/macos-hud/commit/1c353e720707bd4cf896f8b51db7fd0c1c1d39ae))

## [0.15.0](https://github.com/nimble-123/macos-hud/compare/v0.14.0...v0.15.0) (2026-12-23)


### Neue Funktionen

* **app:** add a native macOS window app ([#203](https://github.com/nimble-123/macos-hud/issues/203)) ([1387b11](https://github.com/nimble-123/macos-hud/commit/1387b115da08644b75aef7d2a6dfed17dda04a8c)), refs [#194](https://github.com/nimble-123/macos-hud/issues/194)
* **app:** install the macOS app with Homebrew ([#208](https://github.com/nimble-123/macos-hud/issues/208)) ([f2dfe3e](https://github.com/nimble-123/macos-hud/commit/f2dfe3ea7d41f45bfbd845cf00ebc7d44aff3ba6)), refs [#200](https://github.com/nimble-123/macos-hud/issues/200)
* **updates:** download all Homebrew updates before installing them ([#195](https://github.com/nimble-123/macos-hud/issues/195)) ([f3a8b7e](https://github.com/nimble-123/macos-hud/commit/f3a8b7e6235364154e71dcb5bafa2ecec3471bb5))


### Fehlerbehebungen

* **deps:** update vulnerable and yanked crates ([#197](https://github.com/nimble-123/macos-hud/issues/197)) ([576a7e9](https://github.com/nimble-123/macos-hud/commit/576a7e917111116b48554107e19bbc35e4f79a9f))
* **updates:** show a cask as finished when brew says so ([#207](https://github.com/nimble-123/macos-hud/issues/207)) ([c03766f](https://github.com/nimble-123/macos-hud/commit/c03766f5e9b3cf8586c06075826d603b0eeb97d1))

## [0.14.0](https://github.com/nimble-123/macos-hud/compare/v0.13.0...v0.14.0) (2026-10-18)


### Neue Funktionen

* **overview:** update everything from the overview ([#183](https://github.com/nimble-123/macos-hud/issues/183)) ([3cc9707](https://github.com/nimble-123/macos-hud/commit/3cc9707329951fd626d1b7076d209a6b5e9aade8))
* **settings:** set the scan depth in the settings tab ([#182](https://github.com/nimble-123/macos-hud/issues/182)) ([8328b0c](https://github.com/nimble-123/macos-hud/commit/8328b0c1d73166fe38a47ba854bc753e36299a0f))

## [0.13.0](https://github.com/nimble-123/macos-hud/compare/v0.12.0...v0.13.0) (2026-10-18)


### Neue Funktionen

* **tui:** ask for a restart after hud updated itself ([#178](https://github.com/nimble-123/macos-hud/issues/178)) ([f660c06](https://github.com/nimble-123/macos-hud/commit/f660c065e65537e190aa60697fc1a12aa47df6fd))

## [0.12.0](https://github.com/nimble-123/macos-hud/compare/v0.11.0...v0.12.0) (2026-10-18)


### Neue Funktionen

* **tui:** show the hud version in the tab bar ([#175](https://github.com/nimble-123/macos-hud/issues/175)) ([4dcfa3b](https://github.com/nimble-123/macos-hud/commit/4dcfa3b87b519fb0079a8a348f5d307b511a598e))

## [0.11.0](https://github.com/nimble-123/macos-hud/compare/v0.10.0...v0.11.0) (2026-10-18)


### Neue Funktionen

* **overview:** name updates that need attention ([#159](https://github.com/nimble-123/macos-hud/issues/159)) ([cbf9958](https://github.com/nimble-123/macos-hud/commit/cbf9958dc67eb0ee6361a84edd2462b66a0d9ba9))
* **overview:** show problems of the last 24 hours ([#161](https://github.com/nimble-123/macos-hud/issues/161)) ([b5da680](https://github.com/nimble-123/macos-hud/commit/b5da680f295cfc126845fcf572d167831741a97f))
* **overview:** show repositories with unpushed commits ([#158](https://github.com/nimble-123/macos-hud/issues/158)) ([ea2978a](https://github.com/nimble-123/macos-hud/commit/ea2978a1677c79ca90959711cdc9aa58f3a33537))
* **overview:** show the Codex plan limit when it runs high ([#162](https://github.com/nimble-123/macos-hud/issues/162)) ([c1036f4](https://github.com/nimble-123/macos-hud/commit/c1036f4e70cb0b1ea2151c51b55f98c8ac812939))
* **overview:** warn when disk space runs low ([#163](https://github.com/nimble-123/macos-hud/issues/163)) ([11d1401](https://github.com/nimble-123/macos-hud/commit/11d140142c5fc05c8a6cbb032e958359ec1ea432))
* **workspaces:** collapse workspaces and repositories with nested repositories ([#171](https://github.com/nimble-123/macos-hud/issues/171)) ([2db0a91](https://github.com/nimble-123/macos-hud/commit/2db0a916483083a355c982fd493a1c0c88c3c140))
* **workspaces:** search repositories by name or branch ([#173](https://github.com/nimble-123/macos-hud/issues/173)) ([2d9f479](https://github.com/nimble-123/macos-hud/commit/2d9f47946fb4ea28094d198603c08a5f7cb475af))
* **workspaces:** show only repositories that need attention ([#170](https://github.com/nimble-123/macos-hud/issues/170)) ([6b51a56](https://github.com/nimble-123/macos-hud/commit/6b51a56c594de1e38908ffabef909fd5e1d79576))
* **workspaces:** show repository counts in each workspace header ([#169](https://github.com/nimble-123/macos-hud/issues/169)) ([a91821d](https://github.com/nimble-123/macos-hud/commit/a91821daa2a2995a50242cb81db950776c8613b2))
* **workspaces:** sort repositories by status ([#172](https://github.com/nimble-123/macos-hud/issues/172)) ([5cc802e](https://github.com/nimble-123/macos-hud/commit/5cc802e87062c0765bb9bf7cf1d09ac0a773f3df))

## [0.10.0](https://github.com/nimble-123/macos-hud/compare/v0.9.0...v0.10.0) (2026-10-18)


### Neue Funktionen

* **tui:** confirm a manual fast-forward in the footer ([#142](https://github.com/nimble-123/macos-hud/issues/142)) ([79b3733](https://github.com/nimble-123/macos-hud/commit/79b3733713cc98f957208b5427d999168fd483a1))
* **tui:** install every available update with a ([#145](https://github.com/nimble-123/macos-hud/issues/145)) ([ce670a7](https://github.com/nimble-123/macos-hud/commit/ce670a7632cca5aba37dfbbeddc074458f826d59))


### Fehlerbehebungen

* **git:** treat a deleted upstream branch as no upstream ([#140](https://github.com/nimble-123/macos-hud/issues/140)) ([c8278ac](https://github.com/nimble-123/macos-hud/commit/c8278ac4c07486bf3a0d97d08bbc48342f5ffdd4))

## [0.9.0](https://github.com/nimble-123/macos-hud/compare/v0.8.1...v0.9.0) (2026-10-18)


### Neue Funktionen

* **git:** find repositories nested inside other repositories ([#137](https://github.com/nimble-123/macos-hud/issues/137)) ([18e0584](https://github.com/nimble-123/macos-hud/commit/18e0584647e6bb3a8c9bd2faa8b76048d8f33cce))

## [0.8.1](https://github.com/nimble-123/macos-hud/compare/v0.8.0...v0.8.1) (2026-10-18)


### Fehlerbehebungen

* **tui:** show a progress line while a manual update check runs ([#134](https://github.com/nimble-123/macos-hud/issues/134)) ([da92cb2](https://github.com/nimble-123/macos-hud/commit/da92cb281c50fcc0bdae189884acd8ba5783f678))

## [0.8.0](https://github.com/nimble-123/macos-hud/compare/v0.7.0...v0.8.0) (2026-10-18)


### Neue Funktionen

* **ai:** switch Claude Code and Codex in setup and settings ([#127](https://github.com/nimble-123/macos-hud/issues/127)) ([045593c](https://github.com/nimble-123/macos-hud/commit/045593cd4ca82b19e1ad21a14e10b7d09fb8cd69))
* **tui:** fit tables and bars to the window width ([#130](https://github.com/nimble-123/macos-hud/issues/130)) ([1a58266](https://github.com/nimble-123/macos-hud/commit/1a58266342f1d15400d14801351cb08d6d4377c6))
* **tui:** give Enter a meaning in Workspaces and Log ([#120](https://github.com/nimble-123/macos-hud/issues/120)) ([138b54b](https://github.com/nimble-123/macos-hud/commit/138b54b5997574b0a7c59a8a58d72ad7bccefa1a))
* **tui:** keep everything reachable when a tab does not fit ([#121](https://github.com/nimble-123/macos-hud/issues/121)) ([2978dfa](https://github.com/nimble-123/macos-hud/commit/2978dfae04556f81c97c0425ebe186fe10507567))
* **tui:** label weekdays on both sides of the activity calendars ([#125](https://github.com/nimble-123/macos-hud/issues/125)) ([385c86f](https://github.com/nimble-123/macos-hud/commit/385c86f235dbcddeacae8b9132927e9a8021a09d))
* **tui:** show Nerd Font icons for CPU, memory and processes ([#117](https://github.com/nimble-123/macos-hud/issues/117)) ([ae6203d](https://github.com/nimble-123/macos-hud/commit/ae6203d5dd59ed58409796a63dfe532455a518c1))
* **updates:** say how to fix a missing tool ([#118](https://github.com/nimble-123/macos-hud/issues/118)) ([ed40963](https://github.com/nimble-123/macos-hud/commit/ed409635d9972ec2ccdad5aa00c3f267c27d0af4))


### Fehlerbehebungen

* **ai:** keep a missing reasoning count missing when merging ([#131](https://github.com/nimble-123/macos-hud/issues/131)) ([11bef8e](https://github.com/nimble-123/macos-hud/commit/11bef8e28d9707b466eaa9a9f94e1fa65cc22a26))
* **cli:** name everything --reset-data deletes ([#115](https://github.com/nimble-123/macos-hud/issues/115)) ([ed8987b](https://github.com/nimble-123/macos-hud/commit/ed8987b4f257ee685d7ba068c0640f5a080b107b))
* **config:** write missing tables as sections, not inline ([#128](https://github.com/nimble-123/macos-hud/issues/128)) ([3d2e397](https://github.com/nimble-123/macos-hud/commit/3d2e397ab1edab17f83dd1a84c5025a066239f50))
* **tui:** capitalise labels and name what r does per tab ([#119](https://github.com/nimble-123/macos-hud/issues/119)) ([701bc0b](https://github.com/nimble-123/macos-hud/commit/701bc0bfe26323aa4499fa7684d45fc1cbd1cf61))

## [0.7.0](https://github.com/nimble-123/macos-hud/compare/v0.6.0...v0.7.0) (2026-10-17)


### Neue Funktionen

* **ai:** read Codex usage and show its plan usage ([#102](https://github.com/nimble-123/macos-hud/issues/102)) ([f07ec7d](https://github.com/nimble-123/macos-hud/commit/f07ec7d46697fe5c564e7cb7071c6e45c2dde4ec))

## [0.6.0](https://github.com/nimble-123/macos-hud/compare/v0.5.0...v0.6.0) (2026-10-17)


### Neue Funktionen

* **tui:** add help overlay ([#98](https://github.com/nimble-123/macos-hud/issues/98)) ([9de1532](https://github.com/nimble-123/macos-hud/commit/9de1532745fefb2f93492a53d105601be054fc70))
* **tui:** add key figures to the AI tab ([#94](https://github.com/nimble-123/macos-hud/issues/94)) ([5e51fcc](https://github.com/nimble-123/macos-hud/commit/5e51fcc8410eabf2bb17f9f43769b34fb0a6b62b))
* **tui:** add mouse support ([#99](https://github.com/nimble-123/macos-hud/issues/99)) ([a5bccce](https://github.com/nimble-123/macos-hud/commit/a5bccce68ca2e4d18bc78027f895f22c56183d7f))
* **tui:** add overview with load sparklines and deviations ([#90](https://github.com/nimble-123/macos-hud/issues/90)) ([4a1fff8](https://github.com/nimble-123/macos-hud/commit/4a1fff846272ac9a54d5c6d8384fe3d6ce64b8a8))
* **tui:** show AI activity as a contribution calendar ([#95](https://github.com/nimble-123/macos-hud/issues/95)) ([a3d08b9](https://github.com/nimble-123/macos-hud/commit/a3d08b9a4fe5e029bf50eaa1a419abae3be253a6))
* **tui:** show own git activity as a contribution calendar ([#97](https://github.com/nimble-123/macos-hud/issues/97)) ([435b0e8](https://github.com/nimble-123/macos-hud/commit/435b0e839e01ae833edf54e552ac1c11279f337e))

## [0.5.0](https://github.com/nimble-123/macos-hud/compare/v0.4.0...v0.5.0) (2026-10-17)


### Neue Funktionen

* **domain:** add usage model and price table ([#82](https://github.com/nimble-123/macos-hud/issues/82)) ([d92f723](https://github.com/nimble-123/macos-hud/commit/d92f723fdd55fecba5d8324c12040375fef9c771))
* **tui:** add AI tab with usage and cost per period ([#85](https://github.com/nimble-123/macos-hud/issues/85)) ([a6556d2](https://github.com/nimble-123/macos-hud/commit/a6556d21ac05f2fe40fe6bbaf618f9b261698511))
* **tui:** show telemetry values in the AI tab ([#88](https://github.com/nimble-123/macos-hud/issues/88)) ([3012936](https://github.com/nimble-123/macos-hud/commit/30129369ec9f0138d5100bf4aaeb65ffe259bbc9))
* **usage:** read Claude Code logs and summarise usage per period ([#84](https://github.com/nimble-123/macos-hud/issues/84)) ([cbbd8eb](https://github.com/nimble-123/macos-hud/commit/cbbd8eb560aec40ec7f1beaabb43e73dc3e5e608))
* **usage:** receive Claude Code telemetry on localhost ([#86](https://github.com/nimble-123/macos-hud/issues/86)) ([4fbfbf9](https://github.com/nimble-123/macos-hud/commit/4fbfbf9bfabd794b7ca67e7566f9d9549d8fd0c1))
* **usage:** switch on Claude Code telemetry from the AI tab ([#87](https://github.com/nimble-123/macos-hud/issues/87)) ([578e4f2](https://github.com/nimble-123/macos-hud/commit/578e4f26a5ea46caab55d6c55687ca12104aeb49))

## [0.4.0](https://github.com/nimble-123/macos-hud/compare/v0.3.0...v0.4.0) (2026-10-17)


### Neue Funktionen

* ask before quitting while installations run ([#77](https://github.com/nimble-123/macos-hud/issues/77)) ([9034f08](https://github.com/nimble-123/macos-hud/commit/9034f08ba15285e3c5308aa0b175a688e4bd8935))
* **cli:** add flags to reset configuration and data ([#71](https://github.com/nimble-123/macos-hud/issues/71)) ([9b4fd6b](https://github.com/nimble-123/macos-hud/commit/9b4fd6bcf9657ddc8508e0f005419ada3ef82b44))
* **tui:** add log tab with search and filter ([#75](https://github.com/nimble-123/macos-hud/issues/75)) ([d299b89](https://github.com/nimble-123/macos-hud/commit/d299b8984cc43d48704d315ec874e2ce169346c3))
* **tui:** add settings tab that writes the config in place ([#72](https://github.com/nimble-123/macos-hud/issues/72)) ([00591fc](https://github.com/nimble-123/macos-hud/commit/00591fccd74e7d33d99c6502ae653d321c7bf4a6))
* **tui:** wrap list selection at both ends ([#76](https://github.com/nimble-123/macos-hud/issues/76)) ([c69f29d](https://github.com/nimble-123/macos-hud/commit/c69f29d292cbfa1eda5082a3e9f9d5ea5fc31e29))
* **updates:** install opted-in updates automatically ([#68](https://github.com/nimble-123/macos-hud/issues/68)) ([1317131](https://github.com/nimble-123/macos-hud/commit/131713137815f1faec74fe6d2e8fa5d5796e6b0b))
* **updates:** log the end of the output of successful installs ([#78](https://github.com/nimble-123/macos-hud/issues/78)) ([1e3e41d](https://github.com/nimble-123/macos-hud/commit/1e3e41d030c417c045f0128ef4bd66a40dade5ed))

## [0.3.0](https://github.com/nimble-123/macos-hud/compare/v0.2.0...v0.3.0) (2026-10-17)


### Neue Funktionen

* **app:** run update checks and installations as jobs ([#66](https://github.com/nimble-123/macos-hud/issues/66)) ([727757b](https://github.com/nimble-123/macos-hud/commit/727757b114671097277f3f840f36032f8c9f1fae))
* **tui:** add updates tab with confirmation dialog ([#67](https://github.com/nimble-123/macos-hud/issues/67)) ([95245c2](https://github.com/nimble-123/macos-hud/commit/95245c2563b67c496b23094ef6859a12bb9aa5ec))
* **updates:** add adapter for global npm packages ([#64](https://github.com/nimble-123/macos-hud/issues/64)) ([5975a65](https://github.com/nimble-123/macos-hud/commit/5975a656ee8184451cc867f71b273afa03a17efa))
* **updates:** add install decision, update source port and Homebrew adapter ([#62](https://github.com/nimble-123/macos-hud/issues/62)) ([f1c6631](https://github.com/nimble-123/macos-hud/commit/f1c6631a189caf298f0738b875dec3af5f104381))
* **updates:** add Skills CLI adapter with update-all ([#65](https://github.com/nimble-123/macos-hud/issues/65)) ([6b979da](https://github.com/nimble-123/macos-hud/commit/6b979da89d795e031bfee9a0744344074af4a080))

## [0.2.0](https://github.com/nimble-123/macos-hud/compare/v0.1.0...v0.2.0) (2026-10-17)


### Neue Funktionen

* **release:** attach universal builds and update the Homebrew tap ([#61](https://github.com/nimble-123/macos-hud/issues/61)) ([2384cd3](https://github.com/nimble-123/macos-hud/commit/2384cd3afec89e3f62d1da18d43ebfee43455d31))


### Fehlerbehebungen

* **tui:** show repositories as they are scanned with a progress bar ([#59](https://github.com/nimble-123/macos-hud/issues/59)) ([82e2f1c](https://github.com/nimble-123/macos-hud/commit/82e2f1c181184f952b12a449f7a4b899003b08bd))

## 0.1.0 (2026-10-17)


### Neue Funktionen

* **app:** add workspace scan, sync and manual fast-forward use cases ([#52](https://github.com/nimble-123/macos-hud/issues/52)) ([06195b4](https://github.com/nimble-123/macos-hud/commit/06195b411a7d1b8b9a2ea000004f08f935fdcc57))
* **domain:** add repository status, sync decision and fast-forward permit ([#48](https://github.com/nimble-123/macos-hud/issues/48)) ([0febb1b](https://github.com/nimble-123/macos-hud/commit/0febb1b2973fafc8c9c60523d8c151b5ea23cd40))
* **git:** add GitCli adapter for status, fetch and fast-forward ([#49](https://github.com/nimble-123/macos-hud/issues/49)) ([51b2462](https://github.com/nimble-123/macos-hud/commit/51b24625a1924665ce57650e113dc49730b170cf))
* **infra:** add SQLite store with action log and scan cache ([#51](https://github.com/nimble-123/macos-hud/issues/51)) ([557f515](https://github.com/nimble-123/macos-hud/commit/557f5151159fdce41c14ce122094156c83886188))
* **infra:** load config and resolve the login shell PATH ([#41](https://github.com/nimble-123/macos-hud/issues/41)) ([4cb03ad](https://github.com/nimble-123/macos-hud/commit/4cb03ad7943ac36339ad0a2ccfdb9bf53a3d4cb7))
* **infra:** resolve the login shell PATH in the background ([#54](https://github.com/nimble-123/macos-hud/issues/54)) ([647b132](https://github.com/nimble-123/macos-hud/commit/647b1322232a62a0f72824b094bd7c0a3aa8e35f))
* **tui:** add first-run setup for workspaces and symbol set ([#56](https://github.com/nimble-123/macos-hud/issues/56)) ([e553c09](https://github.com/nimble-123/macos-hud/commit/e553c098752b18976aee2780c7d011fcf8fbd30c))
* **tui:** add i18n, theme resolution and symbol sets ([#39](https://github.com/nimble-123/macos-hud/issues/39)) ([a74c148](https://github.com/nimble-123/macos-hud/commit/a74c148ee42238c9c77dd8d2e18104d9d3920dda))
* **tui:** add terminal lifecycle, file logging and Elm event loop ([#37](https://github.com/nimble-123/macos-hud/issues/37)) ([f6f9b7a](https://github.com/nimble-123/macos-hud/commit/f6f9b7a70ed4f74ecb31ee9d9ffcde0d21e65895))
* **tui:** show workspaces with status, reasons and manual fast-forward ([#55](https://github.com/nimble-123/macos-hud/issues/55)) ([484b568](https://github.com/nimble-123/macos-hud/commit/484b568551de8fc556e403bad05028c96320511e))
