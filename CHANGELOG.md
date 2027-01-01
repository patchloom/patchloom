# Changelog

All notable changes to Patchloom are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## Unreleased

Curated release notes for the next version live in `RELEASE_NOTES.md` when
present (applied to the GitHub Release body by the host job). Versioned
sections below are managed by release-please.


## [0.42.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.42.0...patchloom-v0.42.1) (2027-01-01)


### Bug Fixes

* record each PHP use clause as its own import ([#2896](https://github.com/patchloom/patchloom/issues/2896)) ([77678eb](https://github.com/patchloom/patchloom/commit/77678eb896acae2fa164c722d535f23c65c917b6))

## [0.42.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.41.1...patchloom-v0.42.0) (2026-12-30)


### Features

* replace a literal span in a non-UTF-8 file ([#2891](https://github.com/patchloom/patchloom/issues/2891)) ([d4d98b4](https://github.com/patchloom/patchloom/commit/d4d98b4d88b6ff70c9db851cb6a9b6aac710bc53)), refs [#2890](https://github.com/patchloom/patchloom/issues/2890)

## [0.41.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.41.0...patchloom-v0.41.1) (2026-12-29)


### Bug Fixes

* bump smallvec to 1.16.7 ([#2875](https://github.com/patchloom/patchloom/issues/2875)) ([afab7a4](https://github.com/patchloom/patchloom/commit/afab7a4d29ce1b3fa29c76c2d07d23dc350a2487))
* honor .gitignore before git init ([#2879](https://github.com/patchloom/patchloom/issues/2879)) ([d18f9b1](https://github.com/patchloom/patchloom/commit/d18f9b1631f5ab8409e220db26886b0fc6e3afe5))
* keep ast and search JSON paths portable ([#2880](https://github.com/patchloom/patchloom/issues/2880)) ([0e67006](https://github.com/patchloom/patchloom/commit/0e67006262cdc7886fdc92f5ec0bd45be5584460))
* keep typed paths in doc, read, and tidy JSON ([#2877](https://github.com/patchloom/patchloom/issues/2877)) ([b264734](https://github.com/patchloom/patchloom/commit/b264734a4aca794a8555942b7afe00e675bffa81))
* list a same-file batch miss in refused ([#2882](https://github.com/patchloom/patchloom/issues/2882)) ([614d1a5](https://github.com/patchloom/patchloom/commit/614d1a531fdb9fe5ae29c3382075690929bb6671))
* name the typed path in doc parse errors ([#2878](https://github.com/patchloom/patchloom/issues/2878)) ([77110f6](https://github.com/patchloom/patchloom/commit/77110f608530a27af85dcd08a27104bbb3d7e2e3))
* name the typed path in explain errors ([#2881](https://github.com/patchloom/patchloom/issues/2881)) ([7d3622a](https://github.com/patchloom/patchloom/commit/7d3622ab1f3499f4e9c16265237e24cfd67a3fce))
* name the typed path when a tx plan is missing ([#2883](https://github.com/patchloom/patchloom/issues/2883)) ([eedc11e](https://github.com/patchloom/patchloom/commit/eedc11ee5d749f15fab440218e63f06c418cf737))
* share agent paths and keep every replace miss ([#2884](https://github.com/patchloom/patchloom/issues/2884)) ([0ba346d](https://github.com/patchloom/patchloom/commit/0ba346df04fdc7dca6e5738e01fdb246fdbd9dbe))

## [0.41.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.40.2...patchloom-v0.41.0) (2026-12-23)


### Features

* peel command-string shells and kill a process tree by pid ([#2870](https://github.com/patchloom/patchloom/issues/2870)) ([9a2f178](https://github.com/patchloom/patchloom/commit/9a2f178af90896b6658ee1fdccfcd382bf686a78))

## [0.40.2](https://github.com/patchloom/patchloom/compare/patchloom-v0.40.1...patchloom-v0.40.2) (2026-12-23)


### Bug Fixes

* peel flags before bash -c ([#2862](https://github.com/patchloom/patchloom/issues/2862)) ([2ead315](https://github.com/patchloom/patchloom/commit/2ead315a426549b3f94824115c17252a622d5c41)), refs [#2861](https://github.com/patchloom/patchloom/issues/2861)
* peel glued bash quotes and name missing grammars ([#2864](https://github.com/patchloom/patchloom/issues/2864)) ([e756308](https://github.com/patchloom/patchloom/commit/e75630826adac78996b661ab3a0a64ca94e87733))
* report no grammar for symbol replace ([#2865](https://github.com/patchloom/patchloom/issues/2865)) ([ec9114b](https://github.com/patchloom/patchloom/commit/ec9114b912b106fe7d63a17645dfd990abeef379))

## [0.40.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.40.0...patchloom-v0.40.1) (2026-12-21)


### Bug Fixes

* peel the program inside bash -c and sh -c ([#2856](https://github.com/patchloom/patchloom/issues/2856)) ([bf70573](https://github.com/patchloom/patchloom/commit/bf70573772725a14444d2226125f4a4fc86d043d)), refs [#2855](https://github.com/patchloom/patchloom/issues/2855)
* report kind-only ast replace misses clearly ([#2860](https://github.com/patchloom/patchloom/issues/2860)) ([9b4aa1e](https://github.com/patchloom/patchloom/commit/9b4aa1e999512a7f74f9870416acfde3d62fe117))

## [0.40.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.39.0...patchloom-v0.40.0) (2026-12-19)


### Features

* replace text inside one grammar node kind ([#2854](https://github.com/patchloom/patchloom/issues/2854)) ([f69f0da](https://github.com/patchloom/patchloom/commit/f69f0da4870c1c3bac9c12cc7d9898045075d30d)), refs [#2850](https://github.com/patchloom/patchloom/issues/2850)


### Bug Fixes

* peel Windows command wrappers and extend signature rewrite ([#2846](https://github.com/patchloom/patchloom/issues/2846)) ([c7ae492](https://github.com/patchloom/patchloom/commit/c7ae4923f4044b1afde36569bd13caf26e57276d))
* tighten ast rename and search errors, and update toml_edit ([#2851](https://github.com/patchloom/patchloom/issues/2851)) ([65bdfec](https://github.com/patchloom/patchloom/commit/65bdfecdeee7169694814e84fede4485ce79598b))
* update rmcp to 3.16.0 ([#2852](https://github.com/patchloom/patchloom/issues/2852)) ([1ec0c22](https://github.com/patchloom/patchloom/commit/1ec0c22c21a4696f5e0f78cd876fc5691f0d0740)), refs [#2848](https://github.com/patchloom/patchloom/issues/2848)
* update tree-sitter-c-sharp to 0.25.0 ([#2853](https://github.com/patchloom/patchloom/issues/2853)) ([1ecbe6a](https://github.com/patchloom/patchloom/commit/1ecbe6aff7c2d3330c58c407199d3b1492c10494)), refs [#2849](https://github.com/patchloom/patchloom/issues/2849)

## [0.39.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.38.0...patchloom-v0.39.0) (2026-12-15)


### Features

* add HTML and CSS grammars, regex selectors, UTF-16 tidy, and HTTP bearer ([#2839](https://github.com/patchloom/patchloom/issues/2839)) ([7574a1b](https://github.com/patchloom/patchloom/commit/7574a1b8d2c0b6973478b72ca4515f035f1e05ee))


### Bug Fixes

* rename HTML tag names with ast rename ([#2842](https://github.com/patchloom/patchloom/issues/2842)) ([9a76799](https://github.com/patchloom/patchloom/commit/9a767999722a9b71b594ba3bdb1b109c39ec8a71))

## [0.38.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.12...patchloom-v0.38.0) (2026-12-14)


### Features

* byte file writes, external backups, and entry hashes ([#2793](https://github.com/patchloom/patchloom/issues/2793)) ([8261de6](https://github.com/patchloom/patchloom/commit/8261de6654836323eacfba5daac5b9b76b856714)), closes [#2790](https://github.com/patchloom/patchloom/issues/2790) [#2791](https://github.com/patchloom/patchloom/issues/2791) [#2792](https://github.com/patchloom/patchloom/issues/2792)


### Bug Fixes

* close the review gaps in undo, diff, doc, and ini ([#2832](https://github.com/patchloom/patchloom/issues/2832)) ([3e588ba](https://github.com/patchloom/patchloom/commit/3e588ba9bfddf39fc86d25515bb7c9d01ba24cdc))
* keep dotdot paths and undo errors on the resolved file ([#2795](https://github.com/patchloom/patchloom/issues/2795)) ([58f3a83](https://github.com/patchloom/patchloom/commit/58f3a83485378b508eff7c68aaf317d2d4d518b8))
* keep resolved paths and hashes on one file ([#2823](https://github.com/patchloom/patchloom/issues/2823)) ([f1897e1](https://github.com/patchloom/patchloom/commit/f1897e130932ad15cda1bc890a22a23b93a7d4ac))
* open dotdot spellings at the resolved entry ([#2796](https://github.com/patchloom/patchloom/issues/2796)) ([e46f3f4](https://github.com/patchloom/patchloom/commit/e46f3f4b661adb810132806bce85fcb7bb3a59ae))
* resolve dotdot spellings and the related undo and publish gaps ([#2811](https://github.com/patchloom/patchloom/issues/2811)) ([1355131](https://github.com/patchloom/patchloom/commit/13551311e4f1ad8390c3143f7931e0a47e315125)), closes [#2797](https://github.com/patchloom/patchloom/issues/2797) [#2798](https://github.com/patchloom/patchloom/issues/2798) [#2799](https://github.com/patchloom/patchloom/issues/2799) [#2800](https://github.com/patchloom/patchloom/issues/2800) [#2801](https://github.com/patchloom/patchloom/issues/2801) [#2802](https://github.com/patchloom/patchloom/issues/2802) [#2803](https://github.com/patchloom/patchloom/issues/2803) [#2804](https://github.com/patchloom/patchloom/issues/2804) [#2805](https://github.com/patchloom/patchloom/issues/2805) [#2806](https://github.com/patchloom/patchloom/issues/2806) [#2807](https://github.com/patchloom/patchloom/issues/2807) [#2808](https://github.com/patchloom/patchloom/issues/2808) [#2809](https://github.com/patchloom/patchloom/issues/2809) [#2810](https://github.com/patchloom/patchloom/issues/2810)
* share a pending body and surface a failed read ([#2825](https://github.com/patchloom/patchloom/issues/2825)) ([b4383ec](https://github.com/patchloom/patchloom/commit/b4383ec9fe8dbf857df5c9765f096daaabb9571b))

## [0.37.12](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.11...patchloom-v0.37.12) (2026-12-12)


### Bug Fixes

* bump rmcp, serde, tokio, and the yaml parser ([#2789](https://github.com/patchloom/patchloom/issues/2789)) ([ec5ec57](https://github.com/patchloom/patchloom/commit/ec5ec5797fff975d1fb4d8a6a11d6646194a316b)), closes [#2787](https://github.com/patchloom/patchloom/issues/2787)
* keep exact CLI integers, env comments, and symlink hashes ([#2785](https://github.com/patchloom/patchloom/issues/2785)) ([1c3cd76](https://github.com/patchloom/patchloom/commit/1c3cd7631e7b5d4b2b552a85efac6bea89f83479))
* tell agents the integer, env, and symlink hash contracts ([#2788](https://github.com/patchloom/patchloom/issues/2788)) ([35ca06a](https://github.com/patchloom/patchloom/commit/35ca06aa43ee05ce2e06611bee229a689bd68e6a))

## [0.37.11](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.10...patchloom-v0.37.11) (2026-11-25)


### Bug Fixes

* address an ini key that contains a dot ([#2772](https://github.com/patchloom/patchloom/issues/2772)) ([2008611](https://github.com/patchloom/patchloom/commit/200861176b293996635f9d31e8aeda7fa3691a1e))
* keep a compact YAML flow key in one piece ([#2776](https://github.com/patchloom/patchloom/issues/2776)) ([5dcb94a](https://github.com/patchloom/patchloom/commit/5dcb94a1d051232ce4afb58b8fbb86873acb9477))
* keep an ini assignment that uses a colon ([#2767](https://github.com/patchloom/patchloom/issues/2767)) ([5c3406d](https://github.com/patchloom/patchloom/commit/5c3406d7f86025420bb4b3b64ded4e60c50ceadb))
* keep brackets inside a YAML plain scalar ([#2774](https://github.com/patchloom/patchloom/issues/2774)) ([bbf40a0](https://github.com/patchloom/patchloom/commit/bbf40a0058e388104992d373e1dc7d6e621d0a71))
* keep ini sections, root keys, and duplicate assignments ([#2769](https://github.com/patchloom/patchloom/issues/2769)) ([ec880a8](https://github.com/patchloom/patchloom/commit/ec880a80aa8c83c836f04299363f7be2253d7dcf))
* raise noyalib-serde-yaml and tree-sitter-c-sharp ([#2773](https://github.com/patchloom/patchloom/issues/2773)) ([689dc0d](https://github.com/patchloom/patchloom/commit/689dc0ddccd00ee7b306098fc7605140bb725fc8))

## [0.37.10](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.9...patchloom-v0.37.10) (2026-11-20)


### Bug Fixes

* drop ini keys and sections that doc delete removes ([#2763](https://github.com/patchloom/patchloom/issues/2763)) ([2091007](https://github.com/patchloom/patchloom/commit/20910078bba7fcdbae6deb8eea76233c07ab4188))
* keep env quotes, fenced tables, and the semver gate ([#2759](https://github.com/patchloom/patchloom/issues/2759)) ([c455b34](https://github.com/patchloom/patchloom/commit/c455b34ff41b67976a25f2ab6e8744151a325830))
* keep the newline when deleting an unterminated last line ([#2761](https://github.com/patchloom/patchloom/issues/2761)) ([86347bc](https://github.com/patchloom/patchloom/commit/86347bc55386d6027a1541c109df912d096694cb))
* read a properties value separated by a space or tab ([#2756](https://github.com/patchloom/patchloom/issues/2756)) ([68803ab](https://github.com/patchloom/patchloom/commit/68803ab4d7e250536f1b004541c6f7d22173ccd8)), closes [#2755](https://github.com/patchloom/patchloom/issues/2755)
* scan an ini section once when dropping omitted keys ([#2764](https://github.com/patchloom/patchloom/issues/2764)) ([e9351d4](https://github.com/patchloom/patchloom/commit/e9351d47e9d03ded3cd6a41949c62c076e24f7df))

## [0.37.9](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.8...patchloom-v0.37.9) (2026-11-19)


### Bug Fixes

* do not join a properties comment that ends in a backslash ([#2749](https://github.com/patchloom/patchloom/issues/2749)) ([35d4718](https://github.com/patchloom/patchloom/commit/35d4718f726fbe935136cd5a4866c2e164a1b889)), closes [#2748](https://github.com/patchloom/patchloom/issues/2748)
* say when dedupe-headings actually removed a duplicate ([#2752](https://github.com/patchloom/patchloom/issues/2752)) ([86ceee5](https://github.com/patchloom/patchloom/commit/86ceee504443cb9616b2292e996b656652f0da17))

## [0.37.8](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.7...patchloom-v0.37.8) (2026-11-18)


### Bug Fixes

* accept in-workspace paths the contain guard rejected ([#2734](https://github.com/patchloom/patchloom/issues/2734)) ([5c80333](https://github.com/patchloom/patchloom/commit/5c80333bb9aa693e44a9b2bb22dc53d92b8e1580))
* bump rmcp and quinn past RustSec advisories ([#2730](https://github.com/patchloom/patchloom/issues/2730)) ([81ff67e](https://github.com/patchloom/patchloom/commit/81ff67e350510451024cd8ef75787228d22f30ae))
* do not quote YAML dates the edit did not change ([#2737](https://github.com/patchloom/patchloom/issues/2737)) ([dc7ab7d](https://github.com/patchloom/patchloom/commit/dc7ab7d0bda9058b573b1d98a999eb7645ff8d3e))
* join continued Java properties lines ([#2738](https://github.com/patchloom/patchloom/issues/2738)) ([c5842c0](https://github.com/patchloom/patchloom/commit/c5842c01b4d967e79125291c817614eb75ebc8a2))
* keep tidy unmix from adding a blank line ([#2743](https://github.com/patchloom/patchloom/issues/2743)) ([0f8a4ec](https://github.com/patchloom/patchloom/commit/0f8a4ec989e611c4e8a265a00673435fb5d53bbd)), closes [#2742](https://github.com/patchloom/patchloom/issues/2742)
* name an unresolved extra allow-root ([#2739](https://github.com/patchloom/patchloom/issues/2739)) ([7cb3da5](https://github.com/patchloom/patchloom/commit/7cb3da52b528a2ee6d594ec89a0c54a4dc78969c))
* quote a YAML 0b scalar only when it is the whole token ([#2746](https://github.com/patchloom/patchloom/issues/2746)) ([09cfefc](https://github.com/patchloom/patchloom/commit/09cfefcabbcd35a84be392bfb480bcdeaf9e90a8))
* quote whole YAML scalars, not words inside them ([#2745](https://github.com/patchloom/patchloom/issues/2745)) ([4522fec](https://github.com/patchloom/patchloom/commit/4522fecb8564b85d08723932e80c405d54e297d6))
* reject escaped plan cwd and keep hyphenated YAML scalars ([#2736](https://github.com/patchloom/patchloom/issues/2736)) ([24f2bf9](https://github.com/patchloom/patchloom/commit/24f2bf98503627062c04329317c7852297043f93))

## [0.37.7](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.6...patchloom-v0.37.7) (2026-11-05)


### Bug Fixes

* name the caller path when append refuses a binary file ([#2723](https://github.com/patchloom/patchloom/issues/2723)) ([71e9bb0](https://github.com/patchloom/patchloom/commit/71e9bb02b0f5f7314cf364166fe512c462e2f674)), closes [#2720](https://github.com/patchloom/patchloom/issues/2720)
* name the caller path when file ops refuse ([#2725](https://github.com/patchloom/patchloom/issues/2725)) ([4f82395](https://github.com/patchloom/patchloom/commit/4f823952e4621050da48cb1bce0691d125b70903))

## [0.37.6](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.5...patchloom-v0.37.6) (2026-10-24)


### Bug Fixes

* agree SEARCH/REPLACE dest rules across check, apply, and apply_patch ([#2711](https://github.com/patchloom/patchloom/issues/2711)) ([c3e526c](https://github.com/patchloom/patchloom/commit/c3e526c3828997c220a9f93ba6d2dff505640dad))
* classify contain patch reads and quote YAML 0b strings ([#2712](https://github.com/patchloom/patchloom/issues/2712)) ([13169d7](https://github.com/patchloom/patchloom/commit/13169d75c164c17af823be24575bb255fbc9cea9))
* follow file symlinks on append and prepend ([#2718](https://github.com/patchloom/patchloom/issues/2718)) ([5168a1d](https://github.com/patchloom/patchloom/commit/5168a1db863ca61622a5aaa4a20b4ffba77785c0))
* index multiline search lines once per file ([#2717](https://github.com/patchloom/patchloom/issues/2717)) ([e9725db](https://github.com/patchloom/patchloom/commit/e9725dbfbfbe4838d5effcce2b7c28b5998d21c2))
* let library apply_patch pass replace_all ([#2709](https://github.com/patchloom/patchloom/issues/2709)) ([b6191e6](https://github.com/patchloom/patchloom/commit/b6191e65a486066c34c88fb0ba4f1f659b57d053))
* name the parent when doc set cannot descend into a scalar ([#2719](https://github.com/patchloom/patchloom/issues/2719)) ([093a522](https://github.com/patchloom/patchloom/commit/093a5228bf4c701e27e6558873cc8a9e9b3b5b47))
* refuse renaming a symlink onto its own target ([#2716](https://github.com/patchloom/patchloom/issues/2716)) ([c604b3d](https://github.com/patchloom/patchloom/commit/c604b3dd3b324d80a9f4cc3e3656e99b96e9b5f2))
* state the real read failure kinds ([#2715](https://github.com/patchloom/patchloom/issues/2715)) ([0dd63ef](https://github.com/patchloom/patchloom/commit/0dd63ef0580f77287536d50356566288fdcd4a6a))
* upgrade rustls-webpki and webpki-root-certs ([#2707](https://github.com/patchloom/patchloom/issues/2707)) ([5444306](https://github.com/patchloom/patchloom/commit/54443066e64fe8363a1a633330ee6480f8f2a0e3))

## [0.37.5](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.4...patchloom-v0.37.5) (2026-10-19)


### Bug Fixes

* name MCP operation errors with the relative path ([#2701](https://github.com/patchloom/patchloom/issues/2701)) ([e8af5ea](https://github.com/patchloom/patchloom/commit/e8af5ea6f7b0622ce0594e061dd97384dabaa828)), closes [#2700](https://github.com/patchloom/patchloom/issues/2700)
* name replace_all in SEARCH/REPLACE multi-match errors ([#2703](https://github.com/patchloom/patchloom/issues/2703)) ([0b24799](https://github.com/patchloom/patchloom/commit/0b24799b85a773f5a668d7c1f6d33e0b39634133)), closes [#2702](https://github.com/patchloom/patchloom/issues/2702)
* print the Smithery upload error body ([#2693](https://github.com/patchloom/patchloom/issues/2693)) ([0ecc7f3](https://github.com/patchloom/patchloom/commit/0ecc7f303803a563167e258d95ee3e849597a43f))
* refuse a regex replacement group that is not in the pattern ([#2695](https://github.com/patchloom/patchloom/issues/2695)) ([fe20b2f](https://github.com/patchloom/patchloom/commit/fe20b2f0954f79249079ab1fcad850de6ae1f164))
* return workspace-relative tidy_check paths ([#2699](https://github.com/patchloom/patchloom/issues/2699)) ([c3bdb0c](https://github.com/patchloom/patchloom/commit/c3bdb0c6dbb6b71ef930d5872e0cfd364e441477)), closes [#2698](https://github.com/patchloom/patchloom/issues/2698)
* tell MCP undo preview to set apply ([#2697](https://github.com/patchloom/patchloom/issues/2697)) ([8e9b295](https://github.com/patchloom/patchloom/commit/8e9b295978711c4029f86b0cc0df1a99f048ce22)), closes [#2696](https://github.com/patchloom/patchloom/issues/2696)

## [0.37.4](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.3...patchloom-v0.37.4) (2026-10-18)


### Bug Fixes

* keep a multiline TOML array comment on its item ([#2687](https://github.com/patchloom/patchloom/issues/2687)) ([fa30b8e](https://github.com/patchloom/patchloom/commit/fa30b8ee24eea5fc60bafc7baf9b64ce3d42b8c0))
* keep a multiline toml array's indent when an element changes ([#2684](https://github.com/patchloom/patchloom/issues/2684)) ([bfb3277](https://github.com/patchloom/patchloom/commit/bfb327753492b306f99b683557a3393bb4fe07a1))
* keep a TOML array item's comment when a neighbor is removed ([#2688](https://github.com/patchloom/patchloom/issues/2688)) ([23fc665](https://github.com/patchloom/patchloom/commit/23fc66504ddaa3bafc35d8a66c46973d85115c7f))
* keep a toml inline comment when a scalar changes ([#2683](https://github.com/patchloom/patchloom/issues/2683)) ([10c3dac](https://github.com/patchloom/patchloom/commit/10c3dac960c5321de09baa6cd1f2a5ead47d0f60))
* keep leading zeros in a doc value token ([#2686](https://github.com/patchloom/patchloom/issues/2686)) ([86e761e](https://github.com/patchloom/patchloom/commit/86e761e03045c70fc3c79b7ddab4b302531ad7f9))
* keep toml comments when a key is renamed ([#2685](https://github.com/patchloom/patchloom/issues/2685)) ([d5c72b6](https://github.com/patchloom/patchloom/commit/d5c72b62ccec2858e639884a878aafb1d17daa50))
* keep toml comments when an array grows at one end ([#2682](https://github.com/patchloom/patchloom/issues/2682)) ([e6a5c76](https://github.com/patchloom/patchloom/commit/e6a5c76dbf3e1530c6dfa97bf80dcd67e8181cc3))
* print a missing markdown path's OS error once ([#2681](https://github.com/patchloom/patchloom/issues/2681)) ([d047e87](https://github.com/patchloom/patchloom/commit/d047e87ff010a85ceb11d391567d56c8b7efb300))
* reject replace plans that set both path and glob ([#2692](https://github.com/patchloom/patchloom/issues/2692)) ([95374eb](https://github.com/patchloom/patchloom/commit/95374eb5c364979f3130d9dc2aafe1bf9c2b0f5d))
* reject wildcard doc.ensure, keep toml comments, and surface unreadable deletes ([#2679](https://github.com/patchloom/patchloom/issues/2679)) ([697d43f](https://github.com/patchloom/patchloom/commit/697d43fca68007a57fad83247b4fa1a938750965))

## [0.37.3](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.2...patchloom-v0.37.3) (2026-10-16)


### Bug Fixes

* bump tokio to 1.53.3 ([#2672](https://github.com/patchloom/patchloom/issues/2672)) ([45aa5cc](https://github.com/patchloom/patchloom/commit/45aa5ccce6cbe804fb73c61ff19a24d761d94ddc))
* fail the ci gate when a job is abandoned ([#2678](https://github.com/patchloom/patchloom/issues/2678)) ([0c17a68](https://github.com/patchloom/patchloom/commit/0c17a68b2059bcc9fea6173704065afc0d31f855))
* keep ini spacing and value comments ([#2673](https://github.com/patchloom/patchloom/issues/2673)) ([0110c9e](https://github.com/patchloom/patchloom/commit/0110c9e24c24eedcd3d430bd123d4c25d45b5c85))
* keep upserted bullets in the parent list ([#2675](https://github.com/patchloom/patchloom/issues/2675)) ([edadb0f](https://github.com/patchloom/patchloom/commit/edadb0fa878483a4438aa914c49568ba6eed18d1))
* parse YAML with noyalib instead of unsafe-libyaml ([#2668](https://github.com/patchloom/patchloom/issues/2668)) ([6ae6246](https://github.com/patchloom/patchloom/commit/6ae6246ac7102c28f8d2e7ffe5f960e04a4063ae))
* refuse doc move onto an existing key ([#2676](https://github.com/patchloom/patchloom/issues/2676)) ([ca78c75](https://github.com/patchloom/patchloom/commit/ca78c751912cae7567a9f1205c49b8eb8e4f7bf5))
* stop telling exact misses to use fuzzy opt-in ([#2674](https://github.com/patchloom/patchloom/issues/2674)) ([4c29e7e](https://github.com/patchloom/patchloom/commit/4c29e7e4473628df7ff03067135770fa058e34b0))
* treat mixed array indexes as one doc.move path ([#2677](https://github.com/patchloom/patchloom/issues/2677)) ([9dd9ae2](https://github.com/patchloom/patchloom/commit/9dd9ae2501386b1931ed5619f742dc9c7287c814))

## [0.37.2](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.1...patchloom-v0.37.2) (2026-10-11)


### Bug Fixes

* **doc:** keep TOML integers above i64::MAX exact ([#2655](https://github.com/patchloom/patchloom/issues/2655)) ([398c723](https://github.com/patchloom/patchloom/commit/398c723d30c34e9c0b78e71fe961dd8c1e81154e)), closes [#2654](https://github.com/patchloom/patchloom/issues/2654)
* **mcp:** warn when an inline plan drops an unknown key ([#2659](https://github.com/patchloom/patchloom/issues/2659)) ([3c3679a](https://github.com/patchloom/patchloom/commit/3c3679acac921163f15c064b0cd291b8d70fa9a2))
* **plan:** stop a dropped key from changing the edit ([#2660](https://github.com/patchloom/patchloom/issues/2660)) ([5287def](https://github.com/patchloom/patchloom/commit/5287defe64bc7d54bd3da6c6a0397c6b118aec30))
* reject an unclosed ini section and fail the path-filter gate ([#2657](https://github.com/patchloom/patchloom/issues/2657)) ([2d1ad1a](https://github.com/patchloom/patchloom/commit/2d1ad1ac6436d71054bb79ea2f8090612bce3db4))
* **rename:** name binary and directory moves in preview ([#2666](https://github.com/patchloom/patchloom/issues/2666)) ([132060b](https://github.com/patchloom/patchloom/commit/132060bf672c9fc628e13de6fcd7cbb47cb509e3))

## [0.37.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.37.0...patchloom-v0.37.1) (2026-10-08)


### Bug Fixes

* keep the format timeout after stderr closes ([#2650](https://github.com/patchloom/patchloom/issues/2650)) ([343e100](https://github.com/patchloom/patchloom/commit/343e100b7c5e0bf6aa9340cade366e0b5b003cd6))
* report config format timeouts as format_failed ([#2648](https://github.com/patchloom/patchloom/issues/2648)) ([f73a4da](https://github.com/patchloom/patchloom/commit/f73a4daf1c8754eb3141cdebc1aa3b6342b65fd9))
* stop format hangs, leaked reads, and silent edit bugs ([#2643](https://github.com/patchloom/patchloom/issues/2643)) ([248a7d8](https://github.com/patchloom/patchloom/commit/248a7d8460b2579cbec7714c67255481f5647b9f))

## [0.37.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.36.0...patchloom-v0.37.0) (2026-09-25)


### Features

* agent read windows, content hash, preset, compact MCP JSON ([#2625](https://github.com/patchloom/patchloom/issues/2625)) ([4691cc2](https://github.com/patchloom/patchloom/commit/4691cc2db21c602e588785720e1209ced547bcc6))
* replace one notebook cell source by id ([#2628](https://github.com/patchloom/patchloom/issues/2628)) ([518597c](https://github.com/patchloom/patchloom/commit/518597c03560b04362ce80898792810b8b0a527a))
* slim execute_plan schema and add operation_schema ([#2631](https://github.com/patchloom/patchloom/issues/2631)) ([0e3f2e3](https://github.com/patchloom/patchloom/commit/0e3f2e3a7396ab76a250441e844a5c96245ed587))


### Bug Fixes

* Begin Patch numbered @@, lint path, delete if_exists ([#2606](https://github.com/patchloom/patchloom/issues/2606)) ([6fc9aaa](https://github.com/patchloom/patchloom/commit/6fc9aaa0db0064d835f5e8b997e0bfd5625b77ad)), closes [#2603](https://github.com/patchloom/patchloom/issues/2603) [#2604](https://github.com/patchloom/patchloom/issues/2604) [#2605](https://github.com/patchloom/patchloom/issues/2605)
* **doc:** stop quoting .properties and .ini values ([#2623](https://github.com/patchloom/patchloom/issues/2623)) ([135fadc](https://github.com/patchloom/patchloom/commit/135fadccc9f260818b2dd2ab3b6f2d631ae78eda)), closes [#2612](https://github.com/patchloom/patchloom/issues/2612)
* honor content hash on expanded writes and plan read past EOF ([#2626](https://github.com/patchloom/patchloom/issues/2626)) ([620641a](https://github.com/patchloom/patchloom/commit/620641a02ca831f3c10747eb2485957a30240dd2))
* keep a plain body line that matches a heading query ([#2638](https://github.com/patchloom/patchloom/issues/2638)) ([6837a25](https://github.com/patchloom/patchloom/commit/6837a25a34f4ca5faec0946f1957f5b3a3211931)), closes [#2637](https://github.com/patchloom/patchloom/issues/2637)
* keep hash, preset, and EOL checks on the bytes agents sent ([#2636](https://github.com/patchloom/patchloom/issues/2636)) ([47dd50a](https://github.com/patchloom/patchloom/commit/47dd50abb3498dee2597561c8220e117181ca5df)), closes [#2632](https://github.com/patchloom/patchloom/issues/2632) [#2633](https://github.com/patchloom/patchloom/issues/2633) [#2634](https://github.com/patchloom/patchloom/issues/2634) [#2635](https://github.com/patchloom/patchloom/issues/2635)
* **mcp:** serialize tool writes so pipelined calls all land ([#2621](https://github.com/patchloom/patchloom/issues/2621)) ([8e3b306](https://github.com/patchloom/patchloom/commit/8e3b306b2a718ecf38dc63bdd3a6784c6b0a1ffd)), closes [#2610](https://github.com/patchloom/patchloom/issues/2610)
* **patch:** skip git file-header meta in Begin Patch hunks ([#2608](https://github.com/patchloom/patchloom/issues/2608)) ([8a89d36](https://github.com/patchloom/patchloom/commit/8a89d3653bbb05251290c60500478a07e0bfdb5c))
* **patch:** skip git rename/copy meta in Begin Patch hunks ([#2609](https://github.com/patchloom/patchloom/issues/2609)) ([8d47c47](https://github.com/patchloom/patchloom/commit/8d47c47a2ad4de187f5d18f9e96b29974599bc3d))
* **replace:** keep CRLF files uniform when the needle is LF ([#2622](https://github.com/patchloom/patchloom/issues/2622)) ([47f9a19](https://github.com/patchloom/patchloom/commit/47f9a19868b2cdd1ae48cafd5957c22d714b9114)), closes [#2613](https://github.com/patchloom/patchloom/issues/2613)
* tidy a directory's hidden files from a plan ([#2640](https://github.com/patchloom/patchloom/issues/2640)) ([bf3e813](https://github.com/patchloom/patchloom/commit/bf3e813e58d5d1132cfd55d06a22ad7a6190305b)), closes [#2639](https://github.com/patchloom/patchloom/issues/2639)


### Performance Improvements

* look up source lines from one line-start table ([#2624](https://github.com/patchloom/patchloom/issues/2624)) ([d19f1e2](https://github.com/patchloom/patchloom/commit/d19f1e27b9b3d96a2a8ffdac64754d8c5afcc046)), closes [#2611](https://github.com/patchloom/patchloom/issues/2611)

## [0.36.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.35.1...patchloom-v0.36.0) (2026-09-20)


### Bug Fixes

* **api:** dest-less SEARCH/REPLACE uses apply_patch path ([#2585](https://github.com/patchloom/patchloom/issues/2585)) ([5c7d671](https://github.com/patchloom/patchloom/commit/5c7d6715775bea55bc8cb3eb656c11f098317eab)), closes [#2584](https://github.com/patchloom/patchloom/issues/2584)
* **api:** treat tidy() None EOL as unmix ([#2581](https://github.com/patchloom/patchloom/issues/2581)) ([8fc9541](https://github.com/patchloom/patchloom/commit/8fc954165c6bc7be3f5d2e5bbf8cb4b8ed3029b0)), closes [#2580](https://github.com/patchloom/patchloom/issues/2580)
* **cli:** treat broken stdout pipe as success for ast dumps ([#2586](https://github.com/patchloom/patchloom/issues/2586)) ([1c53b05](https://github.com/patchloom/patchloom/commit/1c53b0505ca142392d201d965ffd596183c1f921))
* **cli:** treat broken stdout pipe as success for search and read ([#2587](https://github.com/patchloom/patchloom/issues/2587)) ([f302698](https://github.com/patchloom/patchloom/commit/f302698c7315d1935de5c6f8556b688b3bbe02f6))
* ignore EPIPE on remaining doc, undo, and listing dumps ([#2601](https://github.com/patchloom/patchloom/issues/2601)) ([f187dea](https://github.com/patchloom/patchloom/commit/f187dea5de969c5ce957a736b469141aa895244a)), closes [#2600](https://github.com/patchloom/patchloom/issues/2600)
* ignore replace jsonl EPIPE and attribute md lint-agents paths ([#2599](https://github.com/patchloom/patchloom/issues/2599)) ([ea89eed](https://github.com/patchloom/patchloom/commit/ea89eedc543a510c65a30dfb33739ad691eae3b5))
* parse SEARCH/REPLACE CRLF and ignore remaining dump EPIPE ([#2594](https://github.com/patchloom/patchloom/issues/2594)) ([ea66225](https://github.com/patchloom/patchloom/commit/ea66225bf4dd35a79e2309bffb38ba59d3f91a89))
* peel extra stars on Begin Patch and stop fuzzy indent growth ([#2591](https://github.com/patchloom/patchloom/issues/2591)) ([d4a9bf6](https://github.com/patchloom/patchloom/commit/d4a9bf64f34aacebb13389472873d8d6354be386))


### Miscellaneous Chores

* release 0.36.0 ([35d7327](https://github.com/patchloom/patchloom/commit/35d73277e33d50a2834bf5c210be1bd8351a5843))

## [0.35.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.35.0...patchloom-v0.35.1) (2026-09-18)


### Bug Fixes

* **api:** commit directory rename and expose doc_set if_exists ([#2572](https://github.com/patchloom/patchloom/issues/2572)) ([92bc7b8](https://github.com/patchloom/patchloom/commit/92bc7b818ca3152a6b408c164076dbbea95b0118)), closes [#2570](https://github.com/patchloom/patchloom/issues/2570) [#2571](https://github.com/patchloom/patchloom/issues/2571)
* **api:** report directory rename as changed in Preview and Check ([#2574](https://github.com/patchloom/patchloom/issues/2574)) ([36702a4](https://github.com/patchloom/patchloom/commit/36702a4751a7cb88e195ad293768b06d8207214c))
* **cli:** do not panic when completions stdout is a closed pipe ([#2577](https://github.com/patchloom/patchloom/issues/2577)) ([fdf868e](https://github.com/patchloom/patchloom/commit/fdf868e6806ee7d89bf4a400af6186be667ef4ea))
* **cli:** treat broken stdout pipe as success for ast deps ([#2579](https://github.com/patchloom/patchloom/issues/2579)) ([cd78205](https://github.com/patchloom/patchloom/commit/cd782055541fcff9d83d89063fc3198905bcbddb)), closes [#2578](https://github.com/patchloom/patchloom/issues/2578) [#2577](https://github.com/patchloom/patchloom/issues/2577)
* **cli:** treat broken stdout pipe as success for large dumps ([#2578](https://github.com/patchloom/patchloom/issues/2578)) ([6e60606](https://github.com/patchloom/patchloom/commit/6e60606fad43da769b6547501f491c569e9a430a))
* **doc:** treat dotted .properties keys as one selector ([#2576](https://github.com/patchloom/patchloom/issues/2576)) ([ff74f91](https://github.com/patchloom/patchloom/commit/ff74f91dbbd49c889b5c945619f7ffb9d16210e5))
* **tidy:** unmix mixed line endings on default tidy fix ([#2575](https://github.com/patchloom/patchloom/issues/2575)) ([3afbcc5](https://github.com/patchloom/patchloom/commit/3afbcc5ea214c98ad6df0e5064040ad1d803ab8d))

## [0.35.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.34.0...patchloom-v0.35.0) (2026-09-18)


### Features

* **doc:** add --if-exists to CLI doc set ([#2556](https://github.com/patchloom/patchloom/issues/2556)) ([4075f62](https://github.com/patchloom/patchloom/commit/4075f623d5ceeecf2956a8b41778b507c97a1749)), closes [#2537](https://github.com/patchloom/patchloom/issues/2537)
* JSONC/KV docs, directory rename undo, and symbol replace/delete ([#2558](https://github.com/patchloom/patchloom/issues/2558)) ([d5d25f4](https://github.com/patchloom/patchloom/commit/d5d25f48e27397d7c2cedfbf1cfa3f43d02d884c)), closes [#2532](https://github.com/patchloom/patchloom/issues/2532) [#2538](https://github.com/patchloom/patchloom/issues/2538) [#2539](https://github.com/patchloom/patchloom/issues/2539)
* **mcp:** explain, tidy check, patch dry-run, and CLI list-files ([#2555](https://github.com/patchloom/patchloom/issues/2555)) ([b815271](https://github.com/patchloom/patchloom/commit/b8152719b1dbfdf06fa067bb56a1d4028aed35c3))
* md/doc include-walk, AST CLI mutators, and plan tree cache ([#2559](https://github.com/patchloom/patchloom/issues/2559)) ([3852a95](https://github.com/patchloom/patchloom/commit/3852a95bc2340cf2e814f9d664678b0fae1693d2))
* plan tidy.fix on directories and C#/Shell/HCL ast deps ([#2557](https://github.com/patchloom/patchloom/issues/2557)) ([b24a2ff](https://github.com/patchloom/patchloom/commit/b24a2ffdc479f0b3ee97ece24b13989fc7c0a82b)), closes [#2534](https://github.com/patchloom/patchloom/issues/2534) [#2544](https://github.com/patchloom/patchloom/issues/2544)


### Bug Fixes

* **ast:** emit Rust trait method signatures in symbol list ([#2554](https://github.com/patchloom/patchloom/issues/2554)) ([7bee60d](https://github.com/patchloom/patchloom/commit/7bee60d98eecf3c1787955194ee222ed62473141))
* **ast:** publish query parse_timeout helpers for library hosts ([#2447](https://github.com/patchloom/patchloom/issues/2447)) ([b0bab2a](https://github.com/patchloom/patchloom/commit/b0bab2a3a07cdc064fad53d17ea2ca5cbfcb28f8)), closes [#2444](https://github.com/patchloom/patchloom/issues/2444)
* **ast:** publish remaining query parse_timeout helpers ([#2450](https://github.com/patchloom/patchloom/issues/2450)) ([76607f3](https://github.com/patchloom/patchloom/commit/76607f33d0fbad12432f2cf4e7a2d23b8686fdff)), closes [#2445](https://github.com/patchloom/patchloom/issues/2445) [#2446](https://github.com/patchloom/patchloom/issues/2446) [#2449](https://github.com/patchloom/patchloom/issues/2449)
* **mcp:** keep Host allowlist on non-loopback HTTP binds ([#2561](https://github.com/patchloom/patchloom/issues/2561)) ([cb05f53](https://github.com/patchloom/patchloom/commit/cb05f534e7aff7961ac60a4d598fd3ae74a31920))
* review issues 2452-2494 ([#2495](https://github.com/patchloom/patchloom/issues/2495)) ([d33e372](https://github.com/patchloom/patchloom/commit/d33e37212443aa6cf77082ee7449329690c56325))
* review issues 2497-up ([#2553](https://github.com/patchloom/patchloom/issues/2553)) ([8b7111b](https://github.com/patchloom/patchloom/commit/8b7111b7b7c90891fc9e775272cdf36d6cc7172b))
* **tidy:** stage scan bytes and refuse stale disk ([#2496](https://github.com/patchloom/patchloom/issues/2496)) ([3e9683b](https://github.com/patchloom/patchloom/commit/3e9683bf7035b9812b784a60d7af6883e53a36b0)), closes [#2494](https://github.com/patchloom/patchloom/issues/2494)
* **undo:** preview rename-back and document directory rename ([#2562](https://github.com/patchloom/patchloom/issues/2562)) ([1704932](https://github.com/patchloom/patchloom/commit/1704932fb06eab7354eeafe96ef2299d58af8433))


### Performance Improvements

* share MCP ToolRouter and measure real work in the PR bench ([#2560](https://github.com/patchloom/patchloom/issues/2560)) ([ad238fa](https://github.com/patchloom/patchloom/commit/ad238fa9dc0ac0920f06a2d6f84560efeb8c4535)), closes [#2551](https://github.com/patchloom/patchloom/issues/2551) [#2552](https://github.com/patchloom/patchloom/issues/2552)

## [0.34.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.33.0...patchloom-v0.34.0) (2026-09-11)


### Bug Fixes

* **api:** fail closed on dest Reject re-check and parse timeouts ([#2412](https://github.com/patchloom/patchloom/issues/2412)) ([f3c074b](https://github.com/patchloom/patchloom/commit/f3c074b8cf68869542e952b391a6704df5323ffb))
* **api:** peel no-files create symlink and patch dest guard ([#2418](https://github.com/patchloom/patchloom/issues/2418)) ([92b637f](https://github.com/patchloom/patchloom/commit/92b637fe34149b0a13c5a1d639a8cabb0f15abfb)), closes [#2417](https://github.com/patchloom/patchloom/issues/2417)
* **api:** peel no-files tidy charset dest guard ([#2419](https://github.com/patchloom/patchloom/issues/2419)) ([c7b7504](https://github.com/patchloom/patchloom/commit/c7b75044e79eed8352ee660c89a12258e6186bbf)), closes [#2418](https://github.com/patchloom/patchloom/issues/2418)
* **api:** resolve md dedupe dest against PathGuard root ([#2396](https://github.com/patchloom/patchloom/issues/2396)) ([8e75992](https://github.com/patchloom/patchloom/commit/8e75992743f6fd9d3d67a378d64a21229168cdef)), closes [#2385](https://github.com/patchloom/patchloom/issues/2385)
* **api:** root library backups at PathGuard workspace ([#2394](https://github.com/patchloom/patchloom/issues/2394)) ([df928d8](https://github.com/patchloom/patchloom/commit/df928d82e9c14635168ad0af4cbc3e57c25aeb25))
* **ast:** fail closed on parse timeout and unknown lang ([#2413](https://github.com/patchloom/patchloom/issues/2413)) ([7768979](https://github.com/patchloom/patchloom/commit/7768979b351470688591e4b3d40ef05f742f2594))
* **ast:** fail closed on parse timeout for deps walk and impact ([#2415](https://github.com/patchloom/patchloom/issues/2415)) ([aad46c3](https://github.com/patchloom/patchloom/commit/aad46c3a5fd823745c413a412cd04fe7374b29c8))
* **ast:** fail closed on parse timeout for dir list and map ([#2416](https://github.com/patchloom/patchloom/issues/2416)) ([19e04d8](https://github.com/patchloom/patchloom/commit/19e04d8519696e46464701d58b1f31150da19bd3)), closes [#2415](https://github.com/patchloom/patchloom/issues/2415)
* **ast:** fail closed on parse timeout for dir refs ([#2417](https://github.com/patchloom/patchloom/issues/2417)) ([8423c6f](https://github.com/patchloom/patchloom/commit/8423c6fbb51b01b5f63aa03b08a999d26353d496))
* **ast:** fail closed on parse timeout for rewrite and remaining ops ([#2414](https://github.com/patchloom/patchloom/issues/2414)) ([8e4d429](https://github.com/patchloom/patchloom/commit/8e4d429d02ad9578d141e098c3864d0911af58ef))
* **ast:** peel empty AST mutate constructs ([#2424](https://github.com/patchloom/patchloom/issues/2424)) ([a0192e2](https://github.com/patchloom/patchloom/commit/a0192e2868557445cdf89dbd64d81bb4b035aa24))
* **ast:** peel empty rename --new and replace --old ([#2423](https://github.com/patchloom/patchloom/issues/2423)) ([c9075c1](https://github.com/patchloom/patchloom/commit/c9075c144cd1423ca4b3ae5ff343008a7f716868)), closes [#2422](https://github.com/patchloom/patchloom/issues/2422)
* **ast:** peel empty rewrite parameters and split symbols ([#2425](https://github.com/patchloom/patchloom/issues/2425)) ([078e7c0](https://github.com/patchloom/patchloom/commit/078e7c0ab51883d725ce9dab08de155cd7633ad3)), closes [#2424](https://github.com/patchloom/patchloom/issues/2424)
* **ast:** peel empty search --pattern as invalid_input ([#2422](https://github.com/patchloom/patchloom/issues/2422)) ([df4c9da](https://github.com/patchloom/patchloom/commit/df4c9da83720deffb9406010e06aa9a7ca97ac9a)), closes [#2421](https://github.com/patchloom/patchloom/issues/2421)
* **ast:** peel leftover empty move prepend and whitespace names ([#2426](https://github.com/patchloom/patchloom/issues/2426)) ([7991253](https://github.com/patchloom/patchloom/commit/79912532b4d16adeeb236742b73940995202e7d0))
* **ast:** scan cwd and share stem match for reverse deps ([#2420](https://github.com/patchloom/patchloom/issues/2420)) ([a8da9f4](https://github.com/patchloom/patchloom/commit/a8da9f41719f07edcd315e646c25c98e88b4e5e6))
* **file:** peel whitespace-only create content ([#2430](https://github.com/patchloom/patchloom/issues/2430)) ([b2e1df1](https://github.com/patchloom/patchloom/commit/b2e1df1715f16b22b137f869fbc56414c019ff06)), closes [#2429](https://github.com/patchloom/patchloom/issues/2429)
* **files:** fill 8 KiB binary probe through short reads ([#2397](https://github.com/patchloom/patchloom/issues/2397)) ([8bade70](https://github.com/patchloom/patchloom/commit/8bade70960c971b0a79e4571bbcad28479ac1344))
* **files:** peel invalid globs as invalid_input ([#2421](https://github.com/patchloom/patchloom/issues/2421)) ([2567ec2](https://github.com/patchloom/patchloom/commit/2567ec221aae190943abc56844959dcddb3d9744)), closes [#2182](https://github.com/patchloom/patchloom/issues/2182)
* library dest guard, parse timeout, and notes-branch delete ([#2411](https://github.com/patchloom/patchloom/issues/2411)) ([a22a1ce](https://github.com/patchloom/patchloom/commit/a22a1ce2c48493300780a80435122191666ae310)), closes [#2404](https://github.com/patchloom/patchloom/issues/2404) [#2405](https://github.com/patchloom/patchloom/issues/2405) [#2406](https://github.com/patchloom/patchloom/issues/2406) [#2407](https://github.com/patchloom/patchloom/issues/2407) [#2408](https://github.com/patchloom/patchloom/issues/2408) [#2409](https://github.com/patchloom/patchloom/issues/2409) [#2410](https://github.com/patchloom/patchloom/issues/2410)
* **md:** peel empty upsert bullets and whitespace inserts ([#2427](https://github.com/patchloom/patchloom/issues/2427)) ([78d42a9](https://github.com/patchloom/patchloom/commit/78d42a9f55896163dc41e41a78798b4e0ea63d25))
* **md:** peel leftover null merge and whitespace injects ([#2429](https://github.com/patchloom/patchloom/issues/2429)) ([517de24](https://github.com/patchloom/patchloom/commit/517de241b89ac32284fc228ef1a2a14663682f30))
* **ops:** fill leftover 8 KiB binary probes through short reads ([#2399](https://github.com/patchloom/patchloom/issues/2399)) ([675f3b3](https://github.com/patchloom/patchloom/commit/675f3b3ca1952ec38ccc0db212d224d6885c2f70)), closes [#2398](https://github.com/patchloom/patchloom/issues/2398) [#2388](https://github.com/patchloom/patchloom/issues/2388)
* sole-path walk, rename parse reuse, and review leftovers ([#2439](https://github.com/patchloom/patchloom/issues/2439)) ([06ea333](https://github.com/patchloom/patchloom/commit/06ea333730480c0e95a51e196446e35040ace3f6))
* **tidy:** character-safe indent handling and typed spec validation ([#2392](https://github.com/patchloom/patchloom/issues/2392)) ([1867713](https://github.com/patchloom/patchloom/commit/18677131cc4fe6f359d01ba4ba4d1d9beff756a9))


### Performance Improvements

* **ast:** cache parser per language and add a parse deadline ([#2402](https://github.com/patchloom/patchloom/issues/2402)) ([0543a91](https://github.com/patchloom/patchloom/commit/0543a916a3d570b7aa246ae3d6c596f651ae46b9)), closes [#2384](https://github.com/patchloom/patchloom/issues/2384)
* **files:** claim par_process_files work from a shared cursor ([#2403](https://github.com/patchloom/patchloom/issues/2403)) ([5394bab](https://github.com/patchloom/patchloom/commit/5394babdd71e5e4d9c1d9a8841e3118f5b9a9a7d))
* **files:** classify text bytes without an extra copy ([#2401](https://github.com/patchloom/patchloom/issues/2401)) ([c130fc1](https://github.com/patchloom/patchloom/commit/c130fc18aba8990a7e9cf4f88c7644b0dbd89f20)), closes [#2382](https://github.com/patchloom/patchloom/issues/2382)
* **search:** cap per-file match materialization ([#2400](https://github.com/patchloom/patchloom/issues/2400)) ([88df081](https://github.com/patchloom/patchloom/commit/88df081a73eeb0be683d8d81dfe008d6f396a181)), closes [#2381](https://github.com/patchloom/patchloom/issues/2381)


### Miscellaneous Chores

* release 0.34.0 ([ac1d338](https://github.com/patchloom/patchloom/commit/ac1d338a66a5cb6891fc0d35d16374f5bbc80ff0))

## [0.33.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.32.0...patchloom-v0.33.0) (2026-09-08)


### Features

* **api:** expose charset on WritePolicyOptions ([#2372](https://github.com/patchloom/patchloom/issues/2372)) ([7f3737f](https://github.com/patchloom/patchloom/commit/7f3737f895d62ffee40644983c79e6e3da4a3abe)), closes [#2300](https://github.com/patchloom/patchloom/issues/2300)


### Bug Fixes

* **api:** honest empty-hunk delete dest peels ([#2301](https://github.com/patchloom/patchloom/issues/2301)) ([09d2913](https://github.com/patchloom/patchloom/commit/09d2913b0d97e296cb229d28a96db43d95352599))
* **api:** honor charset on tidy WritePolicyOptions ([#2373](https://github.com/patchloom/patchloom/issues/2373)) ([552a60b](https://github.com/patchloom/patchloom/commit/552a60b93733855bd9caaa382c6d09edebbd4782))
* **api:** peel not_found on apply_patch_file missing delete ([#2299](https://github.com/patchloom/patchloom/issues/2299)) ([9b99cee](https://github.com/patchloom/patchloom/commit/9b99cee88c0ccd14f239f0e09a90755f6832da85))
* **ast:** map symbol lines with CR-aware offsets ([#2336](https://github.com/patchloom/patchloom/issues/2336)) ([570df85](https://github.com/patchloom/patchloom/commit/570df85b7c1bd8920963be0031c35570494cd388))
* **ast:** number validate errors with CR-aware lines ([#2347](https://github.com/patchloom/patchloom/issues/2347)) ([46a459a](https://github.com/patchloom/patchloom/commit/46a459a76914d2c19f55f50e15c09040c169ccac)), closes [#2344](https://github.com/patchloom/patchloom/issues/2344) [#2333](https://github.com/patchloom/patchloom/issues/2333) [#2342](https://github.com/patchloom/patchloom/issues/2342)
* **ast:** slice symbol bodies with CR-aware line indexes ([#2343](https://github.com/patchloom/patchloom/issues/2343)) ([82977bc](https://github.com/patchloom/patchloom/commit/82977bca49bb6ec6b217fc9952ede1c64f299567))
* **backup:** open //?/C:/ dests with a drive-letter path ([#2319](https://github.com/patchloom/patchloom/issues/2319)) ([8321abf](https://github.com/patchloom/patchloom/commit/8321abfcf5770bdd47febfbd1a91b3b9d7822bae))
* **cli:** dest-glob miss names directory dests, not cwd ([#2371](https://github.com/patchloom/patchloom/issues/2371)) ([cc6e71b](https://github.com/patchloom/patchloom/commit/cc6e71babb01ab41e75a44723338292f0ac5bc5c))
* **cli:** dest-glob recursive locks, walk cap, and miss/plan messages ([#2370](https://github.com/patchloom/patchloom/issues/2370)) ([444746b](https://github.com/patchloom/patchloom/commit/444746b6f68f329d451fc3f23583edb6d4c2f897))
* **cli:** do not set applied true after fail-restore ([#2304](https://github.com/patchloom/patchloom/issues/2304)) ([cf06e8b](https://github.com/patchloom/patchloom/commit/cf06e8bd7036a168c90523364655610e43959299))
* **cli:** peel UTF-16 --files-from as invalid_input ([#2355](https://github.com/patchloom/patchloom/issues/2355)) ([8aa6d00](https://github.com/patchloom/patchloom/commit/8aa6d00bef6a9b0d97bb3e438d71f212afd43c7c)), closes [#2340](https://github.com/patchloom/patchloom/issues/2340)
* **cli:** peel Windows drive-relative --files-from dests ([#2362](https://github.com/patchloom/patchloom/issues/2362)) ([cccb774](https://github.com/patchloom/patchloom/commit/cccb774c74bd3ed716c6b71349d3a34f7f3bb762))
* **cli:** refuse illegal Windows dests as invalid_input ([#2307](https://github.com/patchloom/patchloom/issues/2307)) ([32e9318](https://github.com/patchloom/patchloom/commit/32e9318fb2eb3d795a5ca60e57b036eace05a8f5))
* **cli:** set rollback kind when rename persist hits a share lock ([#2308](https://github.com/patchloom/patchloom/issues/2308)) ([f1052a0](https://github.com/patchloom/patchloom/commit/f1052a0ed8772b2c6ba5bedf2331bc7317898e40))
* **cli:** unlink Windows junctions and refuse ADS paths ([#2305](https://github.com/patchloom/patchloom/issues/2305)) ([9c7dd75](https://github.com/patchloom/patchloom/commit/9c7dd75dc3224602bbba673cb1c1c7cdd538d0e2))
* **containment:** accept \\\\.\\C:\\ dests that name a drive file ([#2323](https://github.com/patchloom/patchloom/issues/2323)) ([000de4d](https://github.com/patchloom/patchloom/commit/000de4d90a5051ca1739ef85febab2bc7566e7a0))
* **containment:** accept local Windows admin-share UNC under --contain ([#2314](https://github.com/patchloom/patchloom/issues/2314)) ([7c35a4c](https://github.com/patchloom/patchloom/commit/7c35a4cc82539a1c3281bcbc102b82a1dfa6f510))
* **containment:** treat //?/C:/ dests as inside the workspace ([#2321](https://github.com/patchloom/patchloom/issues/2321)) ([92964be](https://github.com/patchloom/patchloom/commit/92964be03ac3b0e6c6a8d13449cd351abb4d6a45))
* **containment:** treat IPv6 loopback UNC as local, not ADS ([#2315](https://github.com/patchloom/patchloom/issues/2315)) ([83eb6aa](https://github.com/patchloom/patchloom/commit/83eb6aa71231add092389486fe916177c461a3db)), closes [#2314](https://github.com/patchloom/patchloom/issues/2314)
* **doc:** parse CR-only TOML the same way as YAML ([#2335](https://github.com/patchloom/patchloom/issues/2335)) ([e381e49](https://github.com/patchloom/patchloom/commit/e381e4955c35659976c424dae57030f1ee43eeda))
* **doc:** strip UTF-8 BOM before YAML multi-doc parse ([#2317](https://github.com/patchloom/patchloom/issues/2317)) ([1cbdbf5](https://github.com/patchloom/patchloom/commit/1cbdbf5fdfb14421825cb133f615b8991d139098)), closes [#2311](https://github.com/patchloom/patchloom/issues/2311)
* **file:** peel bare NUL dest as invalid_input on Windows ([#2354](https://github.com/patchloom/patchloom/issues/2354)) ([03ab094](https://github.com/patchloom/patchloom/commit/03ab0948b1db8dfda97ec63c499b4955a4179635)), closes [#2353](https://github.com/patchloom/patchloom/issues/2353)
* **files:** expand positional glob dests on Windows ([#2368](https://github.com/patchloom/patchloom/issues/2368)) ([4650d59](https://github.com/patchloom/patchloom/commit/4650d595ad0ad1da060a273769fccbabe29825f0))
* **files:** match --glob case-insensitively on Windows ([#2309](https://github.com/patchloom/patchloom/issues/2309)) ([632d406](https://github.com/patchloom/patchloom/commit/632d4061a2db9a3c6614721e26872330ec046f4a))
* **files:** match .gitignore case-insensitively on Windows ([#2310](https://github.com/patchloom/patchloom/issues/2310)) ([781bbc9](https://github.com/patchloom/patchloom/commit/781bbc9cc7ba67ddc2492c89837e339e2cfc362a)), closes [#2309](https://github.com/patchloom/patchloom/issues/2309)
* **files:** treat Windows trailing-slash scan dests as present ([#2366](https://github.com/patchloom/patchloom/issues/2366)) ([cd55cf4](https://github.com/patchloom/patchloom/commit/cd55cf4d00afad07f6b0ce899f9716c1a443d244)), closes [#2365](https://github.com/patchloom/patchloom/issues/2365)
* **ops:** accept a leading UTF-8 BOM on JSON, md, and prepend ([#2311](https://github.com/patchloom/patchloom/issues/2311)) ([644d40f](https://github.com/patchloom/patchloom/commit/644d40f94937567b0cb207b9fc515b79401683c2)), closes [#2310](https://github.com/patchloom/patchloom/issues/2310)
* **ops:** treat a leading UTF-8 BOM as outside regex ^ ([#2330](https://github.com/patchloom/patchloom/issues/2330)) ([b755b86](https://github.com/patchloom/patchloom/commit/b755b86f1c6b2b76433d64ee9a5b1782598044a6))
* **ops:** treat a lone CR as a line end in search and md ([#2331](https://github.com/patchloom/patchloom/issues/2331)) ([2084e1f](https://github.com/patchloom/patchloom/commit/2084e1f955d67fd3b12a922d637f19cd5b058bc3))
* **patch:** refuse mixed grammar when headers use a\\ ([#2351](https://github.com/patchloom/patchloom/issues/2351)) ([67c953c](https://github.com/patchloom/patchloom/commit/67c953c695117fed7df7a50fa3749ff4c5ca71e6)), closes [#2350](https://github.com/patchloom/patchloom/issues/2350)
* **patch:** strip a\ and b\ git dest prefixes ([#2349](https://github.com/patchloom/patchloom/issues/2349)) ([1d96c61](https://github.com/patchloom/patchloom/commit/1d96c6155c17adecf1d0547d889870c9f6be3d2d)), closes [#2339](https://github.com/patchloom/patchloom/issues/2339)
* **plan:** accept a leading UTF-8 BOM on tx JSON/YAML/TOML ([#2316](https://github.com/patchloom/patchloom/issues/2316)) ([a093495](https://github.com/patchloom/patchloom/commit/a093495bbb0824f0332dd501a2bbcd2596d5e97e))
* **read:** use CR-aware line numbers for --lines ([#2337](https://github.com/patchloom/patchloom/issues/2337)) ([ca365f7](https://github.com/patchloom/patchloom/commit/ca365f72ce44c92550c58905b89a1651ce6ef8ba)), closes [#2334](https://github.com/patchloom/patchloom/issues/2334)
* **replace:** match regex ^ and $ on mid-file CR ([#2348](https://github.com/patchloom/patchloom/issues/2348)) ([806f3c1](https://github.com/patchloom/patchloom/commit/806f3c1b1b5fac5eaeb429d64ec95f3ac08d034b))
* **replace:** treat regex $ as a CRLF line end like search ([#2326](https://github.com/patchloom/patchloom/issues/2326)) ([cc75780](https://github.com/patchloom/patchloom/commit/cc75780bc8318b59f90a22e1661bd246f682daec))
* **tx:** peel quoted YAML C:\Users paths as invalid_input ([#2357](https://github.com/patchloom/patchloom/issues/2357)) ([90021b8](https://github.com/patchloom/patchloom/commit/90021b8beb3847c3de4b21d531e1477f46af97d8))
* **undo:** restore original casing after case-only rename ([#2346](https://github.com/patchloom/patchloom/issues/2346)) ([a6da15c](https://github.com/patchloom/patchloom/commit/a6da15c339e8e50157dac97af3ec292089182c3b))
* **write:** collapse trailing slashes on Windows dests ([#2364](https://github.com/patchloom/patchloom/issues/2364)) ([f81d654](https://github.com/patchloom/patchloom/commit/f81d654fdf530ec31361bd95d1a6fd705060df90))
* **write:** honor EditorConfig charset utf-8-bom ([#2358](https://github.com/patchloom/patchloom/issues/2358)) ([4c81082](https://github.com/patchloom/patchloom/commit/4c81082e85bf6f664d07aea8b9d5a3747376bdcb))
* **write:** keep a leading BOM outside indent and dedent ([#2374](https://github.com/patchloom/patchloom/issues/2374)) ([55edd04](https://github.com/patchloom/patchloom/commit/55edd044c90244e4eb7fa9d4c1e4f7889fe5f822))
* **write:** keep long name when Apply uses an 8.3 path ([#2306](https://github.com/patchloom/patchloom/issues/2306)) ([c3ac6b4](https://github.com/patchloom/patchloom/commit/c3ac6b447c9a5eeba7e8f9daf89ec1bef63dec11))
* **write:** peel Windows drive-relative and root-relative dests ([#2360](https://github.com/patchloom/patchloom/issues/2360)) ([4d4a3ab](https://github.com/patchloom/patchloom/commit/4d4a3abcc9a5c1e3e59c583dbb61fd806a1dc38b))
* **write:** persist custom NTFS named streams through atomic write ([#2356](https://github.com/patchloom/patchloom/issues/2356)) ([ec12a9f](https://github.com/patchloom/patchloom/commit/ec12a9f175e7d267ce917b40384814b0bd078fa5))
* **write:** persist dests past Windows MAX_PATH ([#2313](https://github.com/patchloom/patchloom/issues/2313)) ([becafe4](https://github.com/patchloom/patchloom/commit/becafe436fc414f819ad164f1dd6cd2aff3deb57))
* **write:** persist Zone.Identifier through atomic rename ([#2312](https://github.com/patchloom/patchloom/issues/2312)) ([7e45499](https://github.com/patchloom/patchloom/commit/7e454997eddf178d9d913f16c5384aa49b626cb2)), closes [#2305](https://github.com/patchloom/patchloom/issues/2305)
* **write:** preserve Windows hardlink siblings on Apply ([#2303](https://github.com/patchloom/patchloom/issues/2303)) ([678f007](https://github.com/patchloom/patchloom/commit/678f00728f799f3912f618ccaa5ba74ec2b9b920)), closes [#1733](https://github.com/patchloom/patchloom/issues/1733)

## [0.32.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.31.0...patchloom-v0.32.0) (2026-09-02)


### Features

* **api:** add doc_keys and doc_len ([#2282](https://github.com/patchloom/patchloom/issues/2282)) ([05f659d](https://github.com/patchloom/patchloom/commit/05f659d937704853cda85c417ecfe7dc0b95831e))


### Bug Fixes

* **api:** apply hunked deletes before unlink ([#2294](https://github.com/patchloom/patchloom/issues/2294)) ([b1e2786](https://github.com/patchloom/patchloom/commit/b1e2786c6928314f40cdd7162cca06e93e94c164))
* **api:** follow symlink targets on content patches ([#2293](https://github.com/patchloom/patchloom/issues/2293)) ([4b3a77e](https://github.com/patchloom/patchloom/commit/4b3a77ed2d662a0dd429d4b618d37e45e10da6fb)), closes [#2290](https://github.com/patchloom/patchloom/issues/2290) [#2291](https://github.com/patchloom/patchloom/issues/2291) [#2292](https://github.com/patchloom/patchloom/issues/2292)
* **api:** report changed on empty-hunk apply_patch delete ([#2289](https://github.com/patchloom/patchloom/issues/2289)) ([aa912f6](https://github.com/patchloom/patchloom/commit/aa912f68ff14027a0e74c2b76850094fb93d9bd1)), closes [#2288](https://github.com/patchloom/patchloom/issues/2288) [#2287](https://github.com/patchloom/patchloom/issues/2287) [#2284](https://github.com/patchloom/patchloom/issues/2284)
* **api:** snapshot regular files on empty-hunk patch delete ([#2287](https://github.com/patchloom/patchloom/issues/2287)) ([848ffb7](https://github.com/patchloom/patchloom/commit/848ffb71f0308d1bdf052dccefeaab5fd4ec3e73)), closes [#2284](https://github.com/patchloom/patchloom/issues/2284) [#2288](https://github.com/patchloom/patchloom/issues/2288)
* **doc:** expand root and sequence-item YAML merge deletes ([#2272](https://github.com/patchloom/patchloom/issues/2272)) ([d9ad2be](https://github.com/patchloom/patchloom/commit/d9ad2bea58314409dcbdec74aa9f7539db2d115d))
* **doc:** fail-closed keys/len and patch delete snapshots ([#2284](https://github.com/patchloom/patchloom/issues/2284)) ([bb718c7](https://github.com/patchloom/patchloom/commit/bb718c7bfab89d08b39ea6b9b9e85196d1b331d0))
* **doc:** keep merge key when growing an inherited YAML array ([#2270](https://github.com/patchloom/patchloom/issues/2270)) ([8e32ce9](https://github.com/patchloom/patchloom/commit/8e32ce9db926cfdc38458307a46c7c74f9717a03))
* **doc:** keep mixed-flow aliases and cap merge depth ([#2267](https://github.com/patchloom/patchloom/issues/2267)) ([27324df](https://github.com/patchloom/patchloom/commit/27324df037fd8996fe9ad318d254983ee8405c68))
* **doc:** keep sibling anchors when deleting inherited merge keys ([#2271](https://github.com/patchloom/patchloom/issues/2271)) ([bbb2f61](https://github.com/patchloom/patchloom/commit/bbb2f61f4f49f98d31655cc481e5f02790fee51e))
* **doc:** keep YAML CST empties and lock agent write honesty ([#2281](https://github.com/patchloom/patchloom/issues/2281)) ([fe41f85](https://github.com/patchloom/patchloom/commit/fe41f859f00f09d7f56ced0d0bde479cb800a26f))
* **doc:** keep YAML CST when emptying a non-last sequence item ([#2277](https://github.com/patchloom/patchloom/issues/2277)) ([f970b15](https://github.com/patchloom/patchloom/commit/f970b15364029c65d53349242d608fb309e07784)), closes [#2274](https://github.com/patchloom/patchloom/issues/2274) [#2275](https://github.com/patchloom/patchloom/issues/2275) [#2276](https://github.com/patchloom/patchloom/issues/2276)
* **doc:** treat empty YAML as object for keys and len ([#2285](https://github.com/patchloom/patchloom/issues/2285)) ([a684d79](https://github.com/patchloom/patchloom/commit/a684d798d9d1abe313a6ad51fb8e8bccc79237a7))
* **doc:** write empty {} after expanding a merge-only site ([#2273](https://github.com/patchloom/patchloom/issues/2273)) ([76d0724](https://github.com/patchloom/patchloom/commit/76d0724c5f0db60d64715823a7daeb652973ae53))
* YAML alias splice dump and proto kind aliases ([#2265](https://github.com/patchloom/patchloom/issues/2265)) ([e28fba5](https://github.com/patchloom/patchloom/commit/e28fba5c8664472a106ba80112b2526e6bf76768))

## [0.31.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.30.0...patchloom-v0.31.0) (2026-08-27)


### Features

* **doc:** convert pure YAML alias to merge on interior edit ([#2243](https://github.com/patchloom/patchloom/issues/2243)) ([7363356](https://github.com/patchloom/patchloom/commit/7363356aefd91991d782e13b44bb1a2494ad8e52)), closes [#2242](https://github.com/patchloom/patchloom/issues/2242)


### Bug Fixes

* **cli:** classify dest parents and set error_kind on JSON failures ([#2258](https://github.com/patchloom/patchloom/issues/2258)) ([3ea4310](https://github.com/patchloom/patchloom/commit/3ea43101bec35162f9b5356303ba27e1d6445353))
* **cli:** limit dest-parent classify to create and rename ([#2259](https://github.com/patchloom/patchloom/issues/2259)) ([bea79d3](https://github.com/patchloom/patchloom/commit/bea79d3ac0e7b6a9085e66f77815e42b4e4531aa)), closes [#2258](https://github.com/patchloom/patchloom/issues/2258)
* **doc:** nth-index YAML mapping aliases that share a key ([#2247](https://github.com/patchloom/patchloom/issues/2247)) ([1e0638f](https://github.com/patchloom/patchloom/commit/1e0638fa223fb152bee865220fa3d3208c60bf07)), closes [#2243](https://github.com/patchloom/patchloom/issues/2243) [#2245](https://github.com/patchloom/patchloom/issues/2245) [#2246](https://github.com/patchloom/patchloom/issues/2246)
* **doc:** treat yaml-edit Sequence::set on *alias as not applied ([#2255](https://github.com/patchloom/patchloom/issues/2255)) ([0d08bf6](https://github.com/patchloom/patchloom/commit/0d08bf67b51dd16d06fcea0c9586704147fbb15b))

## [0.30.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.29.0...patchloom-v0.30.0) (2026-08-24)


### Features

* **api:** Begin Patch apply and unique SEARCH/REPLACE ([#2222](https://github.com/patchloom/patchloom/issues/2222)) ([f82fab5](https://github.com/patchloom/patchloom/commit/f82fab599274b4222e57de1c730a5a31b22fa6c6)), closes [#2219](https://github.com/patchloom/patchloom/issues/2219) [#2220](https://github.com/patchloom/patchloom/issues/2220) [#2221](https://github.com/patchloom/patchloom/issues/2221)
* **api:** SEARCH/REPLACE apply on CLI, MCP, and plan ([#2224](https://github.com/patchloom/patchloom/issues/2224)) ([ceebaaf](https://github.com/patchloom/patchloom/commit/ceebaaf59a66a1b3429e9df2ebb0ac5d39aba2a9)), closes [#2221](https://github.com/patchloom/patchloom/issues/2221) [#2220](https://github.com/patchloom/patchloom/issues/2220)
* **ast:** rewrite consumer imports after ast.move ([#2232](https://github.com/patchloom/patchloom/issues/2232)) ([9294fdf](https://github.com/patchloom/patchloom/commit/9294fdf9823626568663ffb6c9711855d5b2afb7))
* **batch:** honor --if-exists on doc.set and file.delete ([#2235](https://github.com/patchloom/patchloom/issues/2235)) ([24ee4e0](https://github.com/patchloom/patchloom/commit/24ee4e02dd692bfe3f907e43c7afea1f862d2508))
* **selector:** comparison and negation predicates ([#2233](https://github.com/patchloom/patchloom/issues/2233)) ([42f40f8](https://github.com/patchloom/patchloom/commit/42f40f8da2aa56e47b7afe8376a555d24fa9c683))
* **tx:** honor if_exists on doc.set and file.delete ([#2234](https://github.com/patchloom/patchloom/issues/2234)) ([b9a88f5](https://github.com/patchloom/patchloom/commit/b9a88f57e3056943571e9501e5db4611e51fb31d))


### Bug Fixes

* **doc:** keep YAML anchors on unrelated doc.set ([#2228](https://github.com/patchloom/patchloom/issues/2228)) ([6090682](https://github.com/patchloom/patchloom/commit/6090682914b33383352bb4e3ab821cbe8c4ea5f7)), closes [#2227](https://github.com/patchloom/patchloom/issues/2227)

## [0.29.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.28.1...patchloom-v0.29.0) (2026-08-20)


### Features

* **api:** export patch dest helpers and apply git copy ([#2178](https://github.com/patchloom/patchloom/issues/2178)) ([34ac879](https://github.com/patchloom/patchloom/commit/34ac879cdeb3ea195641db6ffa90d71b402a3eb7))
* **api:** for_each on files and lifecycle shell preflight ([#2174](https://github.com/patchloom/patchloom/issues/2174)) ([af7ea82](https://github.com/patchloom/patchloom/commit/af7ea82a08cdc29d806245d905a5b15046b570b4))
* **search:** add --files-without-match (-L) ([#2195](https://github.com/patchloom/patchloom/issues/2195)) ([26c6f8a](https://github.com/patchloom/patchloom/commit/26c6f8a87ae5c7af8321d58ab770381af0d11579)), closes [#2184](https://github.com/patchloom/patchloom/issues/2184)


### Bug Fixes

* **agent-rules:** honor --mode on --surface core ([#2193](https://github.com/patchloom/patchloom/issues/2193)) ([a250b8c](https://github.com/patchloom/patchloom/commit/a250b8c02e70b1a8b2ba5485e359bdd93be8842c)), closes [#2191](https://github.com/patchloom/patchloom/issues/2191)
* **apply-fragment:** copy line indent when the anchor includes spaces ([#2204](https://github.com/patchloom/patchloom/issues/2204)) ([e0d8051](https://github.com/patchloom/patchloom/commit/e0d80515acb66936539b88a024dac59e8633aefa))
* **apply-fragment:** place bare fragments on their own indented line ([#2202](https://github.com/patchloom/patchloom/issues/2202)) ([7d2ba16](https://github.com/patchloom/patchloom/commit/7d2ba16a623a40965984dfe603dc91e18764ec9c)), closes [#2200](https://github.com/patchloom/patchloom/issues/2200)
* **ast:** give validate a message for zero-width parse errors ([#2183](https://github.com/patchloom/patchloom/issues/2183)) ([d81b8b7](https://github.com/patchloom/patchloom/commit/d81b8b7beaad9f269e0666a1af5caf5b608891d5))
* **ast:** match literal tokens in --pattern search ([#2186](https://github.com/patchloom/patchloom/issues/2186)) ([9db4409](https://github.com/patchloom/patchloom/commit/9db4409ffb8cfd2e0c54f498ebf4caff8d124e03)), closes [#2185](https://github.com/patchloom/patchloom/issues/2185)
* **batch:** suggest file.create for bare creat typo ([#2190](https://github.com/patchloom/patchloom/issues/2190)) ([0f5ee89](https://github.com/patchloom/patchloom/commit/0f5ee8993c55e17867d41d87ce56f9c795605271)), closes [#2189](https://github.com/patchloom/patchloom/issues/2189)
* **cli:** list empty-create dests and peel for_each invalid_input ([#2181](https://github.com/patchloom/patchloom/issues/2181)) ([7777af7](https://github.com/patchloom/patchloom/commit/7777af7eeac799a8d613b1dae239180b6a39fecc))
* dest-exists leftovers after patch dest helpers ([#2179](https://github.com/patchloom/patchloom/issues/2179)) ([9b9f27c](https://github.com/patchloom/patchloom/commit/9b9f27c2e9fecfcfd5156e4862169f300aefa918))
* do not add a blank line after apply-fragment --after ([#2209](https://github.com/patchloom/patchloom/issues/2209)) ([42a7186](https://github.com/patchloom/patchloom/commit/42a7186b435febbc9556a76a86ab2b72b28ee13b)), closes [#2204](https://github.com/patchloom/patchloom/issues/2204)
* **doc:** treat . as document root on set ([#2201](https://github.com/patchloom/patchloom/issues/2201)) ([40705cb](https://github.com/patchloom/patchloom/commit/40705cb93079260d51b5be2ff0f75a95eb616f51)), closes [#2197](https://github.com/patchloom/patchloom/issues/2197)
* name search -L all-hits and lock insert-after wrap ([#2210](https://github.com/patchloom/patchloom/issues/2210)) ([50e2d5e](https://github.com/patchloom/patchloom/commit/50e2d5e16b2fb10647783003a770d573a1eee870))
* peel for_each invalid globs as invalid_input ([#2182](https://github.com/patchloom/patchloom/issues/2182)) ([2b0a2fb](https://github.com/patchloom/patchloom/commit/2b0a2fbc691d0e3bfc79816668487aaa8fa1030a))
* **prepend:** drop fake newline escape from --help example ([#2194](https://github.com/patchloom/patchloom/issues/2194)) ([6031272](https://github.com/patchloom/patchloom/commit/6031272495c1039df6347316c6fe570eb0b3c665)), closes [#2192](https://github.com/patchloom/patchloom/issues/2192)
* **replace:** keep line indent on insert-before ([#2188](https://github.com/patchloom/patchloom/issues/2188)) ([795a332](https://github.com/patchloom/patchloom/commit/795a332594b3ff79eb4eaa696d230757300cdc58)), closes [#2187](https://github.com/patchloom/patchloom/issues/2187)
* **search:** say replace --unique instead of tipping --quiet ([#2198](https://github.com/patchloom/patchloom/issues/2198)) ([d85b583](https://github.com/patchloom/patchloom/commit/d85b5830ad1c11a345f2fbb5a997c7c7b619a66e)), closes [#2196](https://github.com/patchloom/patchloom/issues/2196)
* sort backup sessions by recency not filename ([#2215](https://github.com/patchloom/patchloom/issues/2215)) ([8c8de7f](https://github.com/patchloom/patchloom/commit/8c8de7f7edb535f45cea51ace0510bebdecf8365)), closes [#2214](https://github.com/patchloom/patchloom/issues/2214)
* uniquify backup sessions across processes ([#2214](https://github.com/patchloom/patchloom/issues/2214)) ([0352309](https://github.com/patchloom/patchloom/commit/03523099e2992013fa7236724b2f7420c4aa5ab0))

## [0.28.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.28.0...patchloom-v0.28.1) (2026-08-13)


### Bug Fixes

* **batch:** peel content=/old=/new= plan-shaped key prefixes ([#2160](https://github.com/patchloom/patchloom/issues/2160)) ([1869c3a](https://github.com/patchloom/patchloom/commit/1869c3a8eb810e90132313e93a729f7f0e697801))
* patch blank path invalid_input parity ([#2158](https://github.com/patchloom/patchloom/issues/2158)) ([85b2f56](https://github.com/patchloom/patchloom/commit/85b2f56765159e869840dd7ccd8d4df9f9676892))
* peel remaining batch plan-shaped key= prefixes ([#2164](https://github.com/patchloom/patchloom/issues/2164)) ([e3a9199](https://github.com/patchloom/patchloom/commit/e3a9199a58eb178f7920f84c298a191b468672e5))
* restore replacement_text API + residual batch peels ([#2166](https://github.com/patchloom/patchloom/issues/2166)) ([667728a](https://github.com/patchloom/patchloom/commit/667728ad087538daa313b02fdeabe5514c8d0afd))

## [0.28.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.27.0...patchloom-v0.28.0) (2026-08-10)


### ⚠ BREAKING CHANGES

* mark ContainmentError as non_exhaustive ([#2153](https://github.com/patchloom/patchloom/issues/2153))

### Bug Fixes

* empty path reject; honest winget docs ([#2150](https://github.com/patchloom/patchloom/issues/2150)) ([0f8c7e5](https://github.com/patchloom/patchloom/commit/0f8c7e58e73ddbcb9030a6fb3a89dad5b8403690))
* mark ContainmentError as non_exhaustive ([#2153](https://github.com/patchloom/patchloom/issues/2153)) ([220be47](https://github.com/patchloom/patchloom/commit/220be477137c259262e7cd4b02d6948994787d6e))
* MPI blank paths, release-please embed pins, dep bumps ([#2155](https://github.com/patchloom/patchloom/issues/2155)) ([9ecf62a](https://github.com/patchloom/patchloom/commit/9ecf62a20619a4e8784070fcd38cfe0f653a1781))
* PathGuard and MCP reject blank paths ([#2152](https://github.com/patchloom/patchloom/issues/2152)) ([624e612](https://github.com/patchloom/patchloom/commit/624e61272d81978a6f1dacfe48aebba2ef8ce405))

## [0.27.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.26.0...patchloom-v0.27.0) (2026-08-04)


### Features

* **api:** public backup_session_from_error for fail-restore ([#2129](https://github.com/patchloom/patchloom/issues/2129)) ([5aa99d3](https://github.com/patchloom/patchloom/commit/5aa99d3746cdaf05e71e40499d9389f9070956ce)), closes [#2127](https://github.com/patchloom/patchloom/issues/2127)
* suggested_op on predicate write-nav; Homebrew version CI ([#2136](https://github.com/patchloom/patchloom/issues/2136)) ([03caa71](https://github.com/patchloom/patchloom/commit/03caa715c27e65030b05e4539360d611f5b4bf3e)), closes [#2133](https://github.com/patchloom/patchloom/issues/2133) [#2134](https://github.com/patchloom/patchloom/issues/2134)


### Bug Fixes

* fail-restore session peel parity and embed version 0.26 ([#2131](https://github.com/patchloom/patchloom/issues/2131)) ([75ee841](https://github.com/patchloom/patchloom/commit/75ee8415484324a810a382e120b00151fbcb2481))
* navigate_mut intermediate suggested_op from op context ([#2140](https://github.com/patchloom/patchloom/issues/2140)) ([f2f4820](https://github.com/patchloom/patchloom/commit/f2f4820c9a7c2824fbc7b18896cef3cc6a3fb3ed))
* preserve suggested_op on tx JSON path; harden brew re-tap ([#2137](https://github.com/patchloom/patchloom/issues/2137)) ([2b1049d](https://github.com/patchloom/patchloom/commit/2b1049df4737996579917c4d8029043fa42f9b69)), closes [#2133](https://github.com/patchloom/patchloom/issues/2133) [#2134](https://github.com/patchloom/patchloom/issues/2134)

## [0.26.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.25.0...patchloom-v0.26.0) (2026-08-03)


### Bug Fixes

* **api:** PathGuard entry mode for delete and path-only rename ([#2116](https://github.com/patchloom/patchloom/issues/2116)) ([bb0e3dc](https://github.com/patchloom/patchloom/commit/bb0e3dc5647be6e3be89ab5c2c30be11a37dad81))
* **cli,mcp:** entry PathGuard on delete/rename dual paths ([#2117](https://github.com/patchloom/patchloom/issues/2117)) ([44a94d1](https://github.com/patchloom/patchloom/commit/44a94d139eadc8d8c693716862ab02e56197c95d))
* FIFO-safe text probes and entry PathGuard parent escape test ([#2118](https://github.com/patchloom/patchloom/issues/2118)) ([08ddf4c](https://github.com/patchloom/patchloom/commit/08ddf4cc2ddd361332156a45aa52c0e5138010af)), closes [#2113](https://github.com/patchloom/patchloom/issues/2113) [#2115](https://github.com/patchloom/patchloom/issues/2115)
* make force-release-version rewrite manifest key safely ([#2124](https://github.com/patchloom/patchloom/issues/2124)) ([ef0411d](https://github.com/patchloom/patchloom/commit/ef0411d2f6a8a9566afa3a93d38c3faad87377db)), closes [#2114](https://github.com/patchloom/patchloom/issues/2114)
* multi-path FIFO refuse reason not_regular_file ([#2122](https://github.com/patchloom/patchloom/issues/2122)) ([493ffc6](https://github.com/patchloom/patchloom/commit/493ffc66ebfb3da1a794a5a7dfcca31e04e9f321))
* never open FIFOs on rename, backup, or binary probe ([#2113](https://github.com/patchloom/patchloom/issues/2113)) ([e48de85](https://github.com/patchloom/patchloom/commit/e48de853b31e402c6428602b4de3eaf9d930a52d))
* PatchApply entry PathGuard for pure renames ([#2121](https://github.com/patchloom/patchloom/issues/2121)) ([7686e8d](https://github.com/patchloom/patchloom/commit/7686e8d018225108f4c967f6ad6727549b658d51))
* real-world half-apply restore, FIFO diag hang, MCP path honesty ([#2120](https://github.com/patchloom/patchloom/issues/2120)) ([8dfa5fd](https://github.com/patchloom/patchloom/commit/8dfa5fd32f7ea2059dd4d421b27e9ad04a216974))
* search/tidy multi-path FIFO refused not_regular_file ([#2123](https://github.com/patchloom/patchloom/issues/2123)) ([dbb4651](https://github.com/patchloom/patchloom/commit/dbb465178c8cbbfa2b0a9ab0a14ecb97406d564d))


### Documentation

* add release notes for 0.26.0 ([#2125](https://github.com/patchloom/patchloom/issues/2125)) ([a1449fc](https://github.com/patchloom/patchloom/commit/a1449fcc16dcb6f1164bf6f3fde073a68830c92c))

## [0.25.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.24.0...patchloom-v0.25.0) (2026-08-01)


### Features

* **api:** EditResult.style_changed and special-node file_delete ([#2090](https://github.com/patchloom/patchloom/issues/2090)) ([1063a1b](https://github.com/patchloom/patchloom/commit/1063a1b60b49cc0e67c93e3e55d06dc91eb82295))


### Bug Fixes

* **api:** surface backup restore on mutation failure; hardlink write recovery ([#2089](https://github.com/patchloom/patchloom/issues/2089)) ([8be557e](https://github.com/patchloom/patchloom/commit/8be557eef1d717f767c566635959ea11f082c360))
* C-quoted pure renames and Preview changed for path renames ([#2105](https://github.com/patchloom/patchloom/issues/2105)) ([95b7291](https://github.com/patchloom/patchloom/commit/95b7291542f766592fe7e4c105139ee5e8367d7c))
* create already_exists dual-path parity and write mode matrices ([#2098](https://github.com/patchloom/patchloom/issues/2098)) ([0245da7](https://github.com/patchloom/patchloom/commit/0245da7ee9518ec537a4aef6ff608fd264af48be))
* md ambiguous headings, git rename patches, ast dir walk ([#2103](https://github.com/patchloom/patchloom/issues/2103)) ([1a5076a](https://github.com/patchloom/patchloom/commit/1a5076a922b5fb25dde5ed47b5c0d34204b770b3))
* path honesty for git octal, dangling, sole special ([#2110](https://github.com/patchloom/patchloom/issues/2110)) ([f617791](https://github.com/patchloom/patchloom/commit/f617791748e0c526b4605cc87da71f16db4db071))
* path-only rename for symlinks and special nodes ([#2092](https://github.com/patchloom/patchloom/issues/2092)) ([534774e](https://github.com/patchloom/patchloom/commit/534774e1ccb2e73783f87b4b37adee301de9e7b5))
* pure git renames, move_section dest messages, ast .git skip ([#2104](https://github.com/patchloom/patchloom/issues/2104)) ([9bf44a8](https://github.com/patchloom/patchloom/commit/9bf44a81ca91790fa7621e0b56a900b2b5c3a569))
* pure rename patch JSON one row with from/to ([#2108](https://github.com/patchloom/patchloom/issues/2108)) ([34692ff](https://github.com/patchloom/patchloom/commit/34692ff3b2169f5ca5747a09eaca95230d1ae05d)), closes [#2106](https://github.com/patchloom/patchloom/issues/2106)
* real-world create/tx/mcp/patch honesty gaps ([#2099](https://github.com/patchloom/patchloom/issues/2099)) ([ded02cf](https://github.com/patchloom/patchloom/commit/ded02cfa911f53a672706cf8fe213b6ff3dd3fb2))
* real-world for_each guards and CRLF append separators ([#2086](https://github.com/patchloom/patchloom/issues/2086)) ([25084de](https://github.com/patchloom/patchloom/commit/25084de698c6c2d384b98d6417b94101dae2d5f3))
* real-world rename/tx/patch honesty and containment ([#2109](https://github.com/patchloom/patchloom/issues/2109)) ([233d8bb](https://github.com/patchloom/patchloom/commit/233d8bb4b0c11f1d744f33e3c3433cf4db1fdbce))
* refuse patch rename overwrite; multi-surface pure rename locks ([#2107](https://github.com/patchloom/patchloom/issues/2107)) ([44aa789](https://github.com/patchloom/patchloom/commit/44aa789b02cc3986ff57b38b5d19844b981fa756))
* **tx:** restore empty-file deletes on strict validate failure ([#2084](https://github.com/patchloom/patchloom/issues/2084)) ([6b21156](https://github.com/patchloom/patchloom/commit/6b2115670b52fddc89b7ace11ec80935692426d8))

## [0.24.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.23.0...patchloom-v0.24.0) (2026-07-30)


### Features

* agent packaging for dual-host MCP ([#2070](https://github.com/patchloom/patchloom/issues/2070)) ([#2073](https://github.com/patchloom/patchloom/issues/2073)) ([0f8be18](https://github.com/patchloom/patchloom/commit/0f8be1816b9b6a0cffb0acf78254da7cedf98681))
* **api:** export refuse_batch_if_suspicious_fuzzy for hosts ([#2065](https://github.com/patchloom/patchloom/issues/2065)) ([1ac0a3a](https://github.com/patchloom/patchloom/commit/1ac0a3a3d1ffe24d70672cfa3a2fda8b354b323c))
* **mcp:** list_files inventory and competitive gap docs ([#2077](https://github.com/patchloom/patchloom/issues/2077)) ([6a3d16f](https://github.com/patchloom/patchloom/commit/6a3d16fc87dc67dc4b6c65524d65c6d689bf453d)), closes [#2076](https://github.com/patchloom/patchloom/issues/2076)


### Bug Fixes

* **api:** finalize-before-write and atomic multi-file apply ([#2071](https://github.com/patchloom/patchloom/issues/2071)) ([b442e82](https://github.com/patchloom/patchloom/commit/b442e8258da26e97cd782a2bd5efb86ab7688054))
* **mcp:** document AllowIfContained absolute path honesty ([#2075](https://github.com/patchloom/patchloom/issues/2075)) ([f43a90e](https://github.com/patchloom/patchloom/commit/f43a90ecbd354d0278fa042b78e43e5ba33cfed9))
* path absolutize, fuzzy refused, MCP honesty, search nth ([#2069](https://github.com/patchloom/patchloom/issues/2069)) ([d4ec3c0](https://github.com/patchloom/patchloom/commit/d4ec3c0f19421f34b87aace9924d27a5ff43f135))
* real findings wrongly rejected as architecture noise ([#2072](https://github.com/patchloom/patchloom/issues/2072)) ([1ba28d7](https://github.com/patchloom/patchloom/commit/1ba28d7e86544c2b8c0b400f05463d01c18be3f9))


### Performance Improvements

* **mcp:** prune list_files walks at max_depth ([#2080](https://github.com/patchloom/patchloom/issues/2080)) ([d16cac2](https://github.com/patchloom/patchloom/commit/d16cac2ce7b02df40f05c809dc8754e0db8fe120)), closes [#2078](https://github.com/patchloom/patchloom/issues/2078)

## [0.23.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.22.0...patchloom-v0.23.0) (2026-07-30)


### Features

* **api:** path-only non-text rename, apply_fragment_to_file, honesty constructors ([#2035](https://github.com/patchloom/patchloom/issues/2035)) ([f51705c](https://github.com/patchloom/patchloom/commit/f51705c7a291e69f404104a29ffe5e9d121155f9))
* **mcp:** server_info reports version and protocol_version ([#2060](https://github.com/patchloom/patchloom/issues/2060)) ([41209d1](https://github.com/patchloom/patchloom/commit/41209d1147310b429dea5ca07e33a93b41e63851))


### Bug Fixes

* agent honesty for context insert, applied, verify, MCP paths ([#2045](https://github.com/patchloom/patchloom/issues/2045)) ([4349126](https://github.com/patchloom/patchloom/commit/434912654c0a2d05143ed3416030f3d374da706e))
* agent honesty for format_failed, lint exit, kind filter, undo ([#2044](https://github.com/patchloom/patchloom/issues/2044)) ([bcb6f47](https://github.com/patchloom/patchloom/commit/bcb6f47a14a1605928867e4030b6edb54201ef35))
* agent honesty for patch, search, md, AST, tx (R11) ([#2051](https://github.com/patchloom/patchloom/issues/2051)) ([8192e08](https://github.com/patchloom/patchloom/commit/8192e08e925d3763b07c45d97f4a1bf7be63182f))
* docs honesty and batch/MCP agent recovery (MPI) ([#2055](https://github.com/patchloom/patchloom/issues/2055)) ([d1ee673](https://github.com/patchloom/patchloom/commit/d1ee673cf96961d0b4ee82fbecbe61254d023ac7))
* EXDEV rename force-dest safe rollback ([#2048](https://github.com/patchloom/patchloom/issues/2048)) ([a19f066](https://github.com/patchloom/patchloom/commit/a19f0667b911d66bde89f49c0951bc267c1a3065))
* fail-closed positions, for_each empty, patch merge exit, MCP honesty ([#2046](https://github.com/patchloom/patchloom/issues/2046)) ([bbd4337](https://github.com/patchloom/patchloom/commit/bbd43375674d7226093798453c92dddf7fd01f9c))
* jsonl honesty for read/schema/tidy; MCP search; AST empty-scan ([#2049](https://github.com/patchloom/patchloom/issues/2049)) ([f1660dc](https://github.com/patchloom/patchloom/commit/f1660dc8d7817c7194e1bb8c35d62fd1b6bd6ce4))
* lint/search jsonl trailers; AST validate/search/impact honesty ([#2050](https://github.com/patchloom/patchloom/issues/2050)) ([ee01ca4](https://github.com/patchloom/patchloom/commit/ee01ca47677cc837d94b59b4fdba703a34c350b9))
* multi-doc delete, stale delete patches, force rename backup ([#2042](https://github.com/patchloom/patchloom/issues/2042)) ([e9fc0c1](https://github.com/patchloom/patchloom/commit/e9fc0c1935269700c9f0565f6d516773c27c0c6c))
* patch EOF newline, files-from stdin, NotFound peel, ast aliases ([#2043](https://github.com/patchloom/patchloom/issues/2043)) ([833dd0f](https://github.com/patchloom/patchloom/commit/833dd0f76043d2241ddcf2b9fa5ec618d0a3eb0c))
* real-world agent path bugs (case rename, MCP op, YAML CRLF, files-from) ([#2040](https://github.com/patchloom/patchloom/issues/2040)) ([9533392](https://github.com/patchloom/patchloom/commit/9533392bd092afebfd6f5c22ad01d14edfc53861))
* rename empty rewrite only for soft path-only sources ([#2037](https://github.com/patchloom/patchloom/issues/2037)) ([1595c49](https://github.com/patchloom/patchloom/commit/1595c4955131ee7bf2a24f4a76dc57db79da3288))
* strict binary rollback, fuzzy match_count, MCP apply_fragment ([#2041](https://github.com/patchloom/patchloom/issues/2041)) ([fdd49ff](https://github.com/patchloom/patchloom/commit/fdd49ff490411cadec60366105c735b5364d2041))
* undo/status/init honesty, EXDEV rename, MCP search, batch force ([#2047](https://github.com/patchloom/patchloom/issues/2047)) ([cfeb828](https://github.com/patchloom/patchloom/commit/cfeb82855ee71997b82a66fad3886d4cadc6e7a1))

## [0.22.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.21.0...patchloom-v0.22.0) (2026-07-28)


### Features

* **api:** refuse_suspicious_fuzzy on for_agent + content_edits op_honesty ([#2010](https://github.com/patchloom/patchloom/issues/2010)) ([3016fb2](https://github.com/patchloom/patchloom/commit/3016fb22d0982b7554a0bd333621f21c324a2775))
* **api:** tx multi-path widest matched_text + file span refuse ([#2012](https://github.com/patchloom/patchloom/issues/2012)) ([d3c649b](https://github.com/patchloom/patchloom/commit/d3c649bd57b9e8b505ceb8830e5066ddd9aa897a))
* constrained apply-fragment for Morph-class freeform jobs ([#2021](https://github.com/patchloom/patchloom/issues/2021)) ([d167f29](https://github.com/patchloom/patchloom/commit/d167f29da1fc9db80952f999c2f00dd50e9df135))
* **mcp:** PATCHLOOM_MCP_SURFACE=core|full progressive tool pack ([#2015](https://github.com/patchloom/patchloom/issues/2015)) ([1a937af](https://github.com/patchloom/patchloom/commit/1a937afdbf1fc7d5bfe39505a8bdb0b6af5e4e9e))


### Bug Fixes

* apply-fragment marker safety and exit-code tests ([#2022](https://github.com/patchloom/patchloom/issues/2022)) ([f68cb63](https://github.com/patchloom/patchloom/commit/f68cb6369f80b1b2c877963e4293fba9a85a8dba))
* clear code-scanning alerts [#48](https://github.com/patchloom/patchloom/issues/48) and [#49](https://github.com/patchloom/patchloom/issues/49) ([#2023](https://github.com/patchloom/patchloom/issues/2023)) ([3f9b494](https://github.com/patchloom/patchloom/commit/3f9b49471f66a6516732023bba95256a09ff3ee8))
* drop curl|python npm wait (Scorecard [#51](https://github.com/patchloom/patchloom/issues/51)) ([#2025](https://github.com/patchloom/patchloom/issues/2025)) ([1d8cfa1](https://github.com/patchloom/patchloom/commit/1d8cfa1784643967ba7c9467708ee430265d0d86))
* **mcp:** surface-aware handshake instructions for core pack ([#2016](https://github.com/patchloom/patchloom/issues/2016)) ([d82efe1](https://github.com/patchloom/patchloom/commit/d82efe1520585629a693d563d1fc15edfe71a6f1))
* pack MCPB without npm (Scorecard [#50](https://github.com/patchloom/patchloom/issues/50)) ([#2024](https://github.com/patchloom/patchloom/issues/2024)) ([cede3a1](https://github.com/patchloom/patchloom/commit/cede3a1251fba50ce26d08e10be4f9dde8525a12))

## [0.21.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.20.0...patchloom-v0.21.0) (2026-07-27)


### Features

* **api:** fuzzy_span_suspicious for host over-wide fuzzy refuse ([#1982](https://github.com/patchloom/patchloom/issues/1982)) ([0443be5](https://github.com/patchloom/patchloom/commit/0443be50816d53a73e416685ba7029175cb75ff7)), closes [#1981](https://github.com/patchloom/patchloom/issues/1981)


### Bug Fixes

* **api:** polish fuzzy_span_suspicious host contract ([#1984](https://github.com/patchloom/patchloom/issues/1984)) ([fe71d9f](https://github.com/patchloom/patchloom/commit/fe71d9f36cb39d7f90fa09b09b1b331a66b10024))
* **dist:** align Smithery MCP description with differentiated positioning ([#2001](https://github.com/patchloom/patchloom/issues/2001)) ([0cacc23](https://github.com/patchloom/patchloom/commit/0cacc23ee33dd142206f91ff49589236d814c528)), closes [#1987](https://github.com/patchloom/patchloom/issues/1987)
* **mcp:** server.json description within Registry 100-char limit ([#2000](https://github.com/patchloom/patchloom/issues/2000)) ([846fdec](https://github.com/patchloom/patchloom/commit/846fdec966b862f07e1199f018340d96e75ffd65)), closes [#1987](https://github.com/patchloom/patchloom/issues/1987)

## [0.20.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.19.0...patchloom-v0.20.0) (2026-07-27)


### Features

* **api:** Binary/InvalidEncoding peels and force create over non-text prior ([#1969](https://github.com/patchloom/patchloom/issues/1969)) ([c3b4d30](https://github.com/patchloom/patchloom/commit/c3b4d302b8368b6afd9d8b7987b3f583d96aee9e))
* **api:** export is_load_text_strict_fail for embedders ([#1973](https://github.com/patchloom/patchloom/issues/1973)) ([468e069](https://github.com/patchloom/patchloom/commit/468e0698e222ec5d4cbcab423c62e0528805ea61))
* **api:** ReplaceOptions::for_agent shared host preset ([#1971](https://github.com/patchloom/patchloom/issues/1971)) ([6305b54](https://github.com/patchloom/patchloom/commit/6305b5486346ad093966bfc6595e1a069c203a6b))
* is_ambiguous peel and embedder-smoke host peels ([#1967](https://github.com/patchloom/patchloom/issues/1967)) ([ec1024b](https://github.com/patchloom/patchloom/commit/ec1024badccc1a934398915ddf56c2cc41695083))


### Bug Fixes

* **cli:** AST sole-path Binary/InvalidEncoding error_kind emit ([#1974](https://github.com/patchloom/patchloom/issues/1974)) ([201c28b](https://github.com/patchloom/patchloom/commit/201c28b520bd4eebcc1731e457384d6223fb90ca))
* **cli:** preserve Binary/InvalidEncoding on remaining load remappers ([#1970](https://github.com/patchloom/patchloom/issues/1970)) ([cccc81e](https://github.com/patchloom/patchloom/commit/cccc81e56e9c9bd5df7bdf80d3ba238926a2762a)), closes [#1963](https://github.com/patchloom/patchloom/issues/1963) [#1969](https://github.com/patchloom/patchloom/issues/1969)
* load_text_strict helper, md binary emit, Windows validate flake ([#1972](https://github.com/patchloom/patchloom/issues/1972)) ([427e8f4](https://github.com/patchloom/patchloom/commit/427e8f4925faf740dc50678bed5a9c0f50ac6153))

## [0.19.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.18.0...patchloom-v0.19.0) (2026-07-25)


### Features

* complete public EditErrorKind bool peels ([#1959](https://github.com/patchloom/patchloom/issues/1959)) ([a4a3136](https://github.com/patchloom/patchloom/commit/a4a3136509c59b4e53594705ff693cd4600a6d95))
* public is_not_found/is_conflicts/is_changes_detected peels ([#1958](https://github.com/patchloom/patchloom/issues/1958)) ([0287d97](https://github.com/patchloom/patchloom/commit/0287d97443585d30278880989995becc9dcb0c3a))


### Bug Fixes

* append EditErrorKind variants after FormatFailed ([#1955](https://github.com/patchloom/patchloom/issues/1955)) ([4b3ea56](https://github.com/patchloom/patchloom/commit/4b3ea568bc7ef6a22df76bf192d509c2eaff65e3))
* library peels for already_exists and CLI error_kind strings ([#1950](https://github.com/patchloom/patchloom/issues/1950)) ([888227a](https://github.com/patchloom/patchloom/commit/888227a06f0a0219a8cc96738135ffc49312770b)), closes [#1947](https://github.com/patchloom/patchloom/issues/1947) [#1948](https://github.com/patchloom/patchloom/issues/1948)
* lychee exclude-path for RELEASE_NOTES; create force hints ([#1952](https://github.com/patchloom/patchloom/issues/1952)) ([8a8f92b](https://github.com/patchloom/patchloom/commit/8a8f92bea5cb142fe5996082639b8c2901e3a39b))

## [0.18.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.17.0...patchloom-v0.18.0) (2026-07-24)


### Features

* find_backup_roots and structured GuardRejected for file ops ([#1938](https://github.com/patchloom/patchloom/issues/1938)) ([c1ee516](https://github.com/patchloom/patchloom/commit/c1ee5169963164db08d8aee86cc611fac1185f44))


### Bug Fixes

* batch replace --new flag gets PATH OLD NEW hint ([#1942](https://github.com/patchloom/patchloom/issues/1942)) ([757879f](https://github.com/patchloom/patchloom/commit/757879fdde7af5127e3d4dcc6a907f3b41ba32e7))
* raise did-you-mean bar for similar_targets noise ([#1941](https://github.com/patchloom/patchloom/issues/1941)) ([01a2387](https://github.com/patchloom/patchloom/commit/01a238783298527536e34d3067c8f7505f2f512d))
* stop doubling OS detail in agent error JSON ([#1929](https://github.com/patchloom/patchloom/issues/1929)) ([35b9a29](https://github.com/patchloom/patchloom/commit/35b9a29ff84245795ed1aa74973271000b889b8a))
* tidy check JSON error_kind changes_detected ([#1940](https://github.com/patchloom/patchloom/issues/1940)) ([1d7e185](https://github.com/patchloom/patchloom/commit/1d7e1856d4b68114289de4f98031d51c77f6a9bd))
* use dunce::canonicalize for PathGuard (Windows UNC) ([#1932](https://github.com/patchloom/patchloom/issues/1932)) ([14bfa87](https://github.com/patchloom/patchloom/commit/14bfa87992ced00655d6f55f1def8075dc5532e6)), closes [#1931](https://github.com/patchloom/patchloom/issues/1931)

## [0.17.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.16.0...patchloom-v0.17.0) (2026-07-23)


### Features

* library doc_merge selector and embedder text I/O surface ([#1913](https://github.com/patchloom/patchloom/issues/1913)) ([0abfb40](https://github.com/patchloom/patchloom/commit/0abfb40d0b78d901112eba227e5d5a1d506deb47)), closes [#1909](https://github.com/patchloom/patchloom/issues/1909) [#1910](https://github.com/patchloom/patchloom/issues/1910)


### Bug Fixes

* clarify init skip when AGENTS.md is not written ([#1922](https://github.com/patchloom/patchloom/issues/1922)) ([4323811](https://github.com/patchloom/patchloom/commit/4323811d91c651c8b2fae2ad5fb1feab8a25ae18))
* doc.merge catalog blurb mentions multi-doc selector ([#1917](https://github.com/patchloom/patchloom/issues/1917)) ([58e3f7a](https://github.com/patchloom/patchloom/commit/58e3f7a7e441450493ae69ef42d164319e33323c))
* keep Permission denied and invalid_input on unreadable sole paths ([#1925](https://github.com/patchloom/patchloom/issues/1925)) ([cec22bd](https://github.com/patchloom/patchloom/commit/cec22bd920798a0ddc509d2bf7dbac8cc88597be))
* load errors keep OS detail without double-wrap ([#1926](https://github.com/patchloom/patchloom/issues/1926)) ([8dd6987](https://github.com/patchloom/patchloom/commit/8dd698735451e6d2c4e1501e3dec74f9fccee6d5))
* publish MCP Registry after crates and npm ([#1908](https://github.com/patchloom/patchloom/issues/1908)) ([4ee64e8](https://github.com/patchloom/patchloom/commit/4ee64e8f401fb786403b033f8ca432cbc71e398e))
* set error_kind on patch check multi-file JSON failures ([#1924](https://github.com/patchloom/patchloom/issues/1924)) ([322486c](https://github.com/patchloom/patchloom/commit/322486cf22563700cf2233d7ec9a1698f4ab1a83))
* sole unreadable path error without double-wrap ([#1916](https://github.com/patchloom/patchloom/issues/1916)) ([ec40404](https://github.com/patchloom/patchloom/commit/ec4040411fb8a169d84e90199fb9659c11f4dec2))
* stop double-wrapping load_text_strict IO errors ([#1918](https://github.com/patchloom/patchloom/issues/1918)) ([8df2b48](https://github.com/patchloom/patchloom/commit/8df2b48c90513681109120d5477e94d00936272a))

## [0.16.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.15.3...patchloom-v0.16.0) (2026-07-22)


### Features

* doc.merge optional selector for multi-doc ([#1886](https://github.com/patchloom/patchloom/issues/1886)) ([50339e3](https://github.com/patchloom/patchloom/commit/50339e3c458b6537f3a5c6e0854b0e0ef4c03b04))
* EditErrorKind::TypeError and public is_binary_file ([#1889](https://github.com/patchloom/patchloom/issues/1889)) ([da51b7b](https://github.com/patchloom/patchloom/commit/da51b7bc91f955bafa22be627b3ddd1550556324))
* one text I/O honesty layer for sole-path loads ([#1895](https://github.com/patchloom/patchloom/issues/1895)) ([11e2539](https://github.com/patchloom/patchloom/commit/11e253968267a5217454927a197fbf6ca60b6de2)), closes [#1894](https://github.com/patchloom/patchloom/issues/1894)


### Bug Fixes

* assert-count and ast list honor unreadable empty scans ([#1905](https://github.com/patchloom/patchloom/issues/1905)) ([c2753d6](https://github.com/patchloom/patchloom/commit/c2753d696633c5d9a1cd6821765dd3f97723d7ac))
* complete text I/O honesty for CLI patch and multi-path refuse ([#1901](https://github.com/patchloom/patchloom/issues/1901)) ([70870e8](https://github.com/patchloom/patchloom/commit/70870e8e200ef24c4565ed0245c308c796d63282)), closes [#1896](https://github.com/patchloom/patchloom/issues/1896) [#1894](https://github.com/patchloom/patchloom/issues/1894)
* empty multi-path scan must not mask unreadable as no_matches ([#1904](https://github.com/patchloom/patchloom/issues/1904)) ([5a40f52](https://github.com/patchloom/patchloom/commit/5a40f52ad019fc49529d85c87e03b708ea1624cc))
* fail sole non-text before soft-skip scan log ([#1899](https://github.com/patchloom/patchloom/issues/1899)) ([af40aba](https://github.com/patchloom/patchloom/commit/af40aba2db7db9396d59979de063259bc0ac317c)), closes [#1898](https://github.com/patchloom/patchloom/issues/1898)
* finish text I/O honesty Strict/SoftSkip loaders ([#1897](https://github.com/patchloom/patchloom/issues/1897)) ([bd27995](https://github.com/patchloom/patchloom/commit/bd27995b5fe2af39b66158b1cdcd7eaad482c22e))
* line-oriented insert_before/after by default ([#1888](https://github.com/patchloom/patchloom/issues/1888)) ([e099065](https://github.com/patchloom/patchloom/commit/e0990654f07ad83dd1e1b570804d12f1a699abd0))
* preserve file EOL in line-oriented insert separators ([#1892](https://github.com/patchloom/patchloom/issues/1892)) ([280ec15](https://github.com/patchloom/patchloom/commit/280ec15adeb2c903b12e1a9557ea52f4ae3cb458))
* refuse sole binary on MCP/tx path replace ([#1893](https://github.com/patchloom/patchloom/issues/1893)) ([983997f](https://github.com/patchloom/patchloom/commit/983997f98787bda911fa0d14e432c26f831651ca))
* report file.rename as renamed in tx/batch JSON ([#1887](https://github.com/patchloom/patchloom/issues/1887)) ([2e394a3](https://github.com/patchloom/patchloom/commit/2e394a3c40779c8b2f6b15bd01fb3d99b27b07c0))
* sole explicit binary AST paths are invalid_input ([#1881](https://github.com/patchloom/patchloom/issues/1881)) ([a6cab85](https://github.com/patchloom/patchloom/commit/a6cab85aaa473f2c7356c4b0a5ec5c97a2d06cb7))
* sole invalid UTF-8 is invalid_input; patch binary kind ([#1898](https://github.com/patchloom/patchloom/issues/1898)) ([fc5972f](https://github.com/patchloom/patchloom/commit/fc5972f7f56562d9d0f260e219d5d6bb9ed15190))
* sole unreadable path is invalid_input not no_matches ([#1903](https://github.com/patchloom/patchloom/issues/1903)) ([b1e64ce](https://github.com/patchloom/patchloom/commit/b1e64cecfede2c07e94e0f1552e0c59caf161f4a))
* tidy --files-from non-text honesty and sole-scan helper ([#1902](https://github.com/patchloom/patchloom/issues/1902)) ([5030d94](https://github.com/patchloom/patchloom/commit/5030d942ce8784fe2491f688c7328f3e8f7e9b90))
* treat CR/CRLF as whole-line insert boundaries ([#1890](https://github.com/patchloom/patchloom/issues/1890)) ([1e12bdc](https://github.com/patchloom/patchloom/commit/1e12bdcf212a48ebbba285757969a01360f4bca1))

## [0.15.3](https://github.com/patchloom/patchloom/compare/patchloom-v0.15.2...patchloom-v0.15.3) (2026-07-20)


### Bug Fixes

* agent honesty for pre-write applied and batch replace order ([#1856](https://github.com/patchloom/patchloom/issues/1856)) ([4e50e3b](https://github.com/patchloom/patchloom/commit/4e50e3b7141370df8926070bb09376ffcae96c4e))
* empty --files-from honesty for search and tidy ([#1861](https://github.com/patchloom/patchloom/issues/1861)) ([c0c7049](https://github.com/patchloom/patchloom/commit/c0c70497fe01639d9874f19032e9e1d54fa8774d))
* honest explain for md section bounds and dedupe discard ([#1865](https://github.com/patchloom/patchloom/issues/1865)) ([99422e1](https://github.com/patchloom/patchloom/commit/99422e1e1cc09cab5d3beb18cab5f535ae4275b2))
* MCP md_lint JSON envelope matches CLI ([#1859](https://github.com/patchloom/patchloom/issues/1859)) ([#1860](https://github.com/patchloom/patchloom/issues/1860)) ([c799d90](https://github.com/patchloom/patchloom/commit/c799d90349d84a1bb64ac51577ad0276051ca036))
* md lint-agents JSON envelope; replace context structs ([#1858](https://github.com/patchloom/patchloom/issues/1858)) ([b6f157c](https://github.com/patchloom/patchloom/commit/b6f157c8c812df37d108766672ccf271bc6f88fb))
* multi-doc bare-key honesty for doc has and keys ([#1871](https://github.com/patchloom/patchloom/issues/1871)) ([f47d655](https://github.com/patchloom/patchloom/commit/f47d65561fabf8f3846d6041363aa7952a073f6c))
* multi-doc bare-key type_error for append/delete/update ([#1873](https://github.com/patchloom/patchloom/issues/1873)) ([1d16992](https://github.com/patchloom/patchloom/commit/1d16992c268b0636c78a86b86e1bd082c8ea6527))
* multi-doc bare-key type_error for doc move ([#1874](https://github.com/patchloom/patchloom/issues/1874)) ([2a23f33](https://github.com/patchloom/patchloom/commit/2a23f3371440ea3a968816871c391f6b63f498f0))
* multi-doc doc get bare key type_error hint ([#1862](https://github.com/patchloom/patchloom/issues/1862)) ([87c8303](https://github.com/patchloom/patchloom/commit/87c8303ce0a4808b71303beb2050bc0e0a88ca68))
* multi-doc merge array refuse + sole binary search honesty ([#1875](https://github.com/patchloom/patchloom/issues/1875)) ([a1bc515](https://github.com/patchloom/patchloom/commit/a1bc51591daa013351a22e2469b8bc805463a423))
* publish Smithery MCPB via REST API ([#1868](https://github.com/patchloom/patchloom/issues/1868)) ([6935ab5](https://github.com/patchloom/patchloom/commit/6935ab56e54fe1b201c11a16c1d3fabf1768033c))
* refuse binary targets on read ([#1876](https://github.com/patchloom/patchloom/issues/1876)) ([bb5e6b9](https://github.com/patchloom/patchloom/commit/bb5e6b9356c4c814fe23f06b0a4065cff5b79b3d))
* refuse doc merge object overlay on multi-doc array root ([#1872](https://github.com/patchloom/patchloom/issues/1872)) ([ccff9b3](https://github.com/patchloom/patchloom/commit/ccff9b3a00d894d0aed0cf3866fc7826977c740f))
* search multi-path refused[] for binary co-paths ([#1877](https://github.com/patchloom/patchloom/issues/1877)) ([f45afe5](https://github.com/patchloom/patchloom/commit/f45afe582d3ac79fbaad05c2fd870236ea3800be))
* tidy multi-path binary refused[] and md sole binary honesty ([#1878](https://github.com/patchloom/patchloom/issues/1878)) ([cb01061](https://github.com/patchloom/patchloom/commit/cb01061799bdf394553d66daa1a209141bf36607))

## [0.15.2](https://github.com/patchloom/patchloom/compare/patchloom-v0.15.1...patchloom-v0.15.2) (2026-07-18)


### Bug Fixes

* agent honesty for contain, init JSON, names table, applied ([#1845](https://github.com/patchloom/patchloom/issues/1845)) ([136db8f](https://github.com/patchloom/patchloom/commit/136db8f2684e119765dcd715b0cd823d1e7afa34))
* agent honesty for doc query, tidy.fix, md/AST docs ([#1846](https://github.com/patchloom/patchloom/issues/1846)) ([e9e75a1](https://github.com/patchloom/patchloom/commit/e9e75a179209853d024bcd2a02965c5f66c10f7d))
* agent JSON honesty for replace mode, undo, and format_failed ([#1836](https://github.com/patchloom/patchloom/issues/1836)) ([dc765e6](https://github.com/patchloom/patchloom/commit/dc765e6a2c41762376404ee6ee92261c246c7ec6))
* honor tidy.fix plan write_policy; lock doc query envelopes ([#1848](https://github.com/patchloom/patchloom/issues/1848)) ([ffedb27](https://github.com/patchloom/patchloom/commit/ffedb270e862b2717d0ea2f036a92130bd1df9da))
* include applied on plan/batch/tx JSON ([#1851](https://github.com/patchloom/patchloom/issues/1851)) ([194e3e4](https://github.com/patchloom/patchloom/commit/194e3e415a6ec35219d96c79b50fcba6f0c1e370))
* tidy.fix op write-policy survives commit ([#1849](https://github.com/patchloom/patchloom/issues/1849)) ([59da347](https://github.com/patchloom/patchloom/commit/59da3478cb9a29f00f419ddfd4ec23a893fb9270))

## [0.15.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.15.0...patchloom-v0.15.1) (2026-07-17)


### Bug Fixes

* agent JSON honesty for Bline consumers ([#1791](https://github.com/patchloom/patchloom/issues/1791)-[#1798](https://github.com/patchloom/patchloom/issues/1798)) ([#1814](https://github.com/patchloom/patchloom/issues/1814)) ([7c04653](https://github.com/patchloom/patchloom/commit/7c0465354a17f08430e332e9391395bd18a29f65)), closes [#1792](https://github.com/patchloom/patchloom/issues/1792) [#1793](https://github.com/patchloom/patchloom/issues/1793) [#1794](https://github.com/patchloom/patchloom/issues/1794) [#1795](https://github.com/patchloom/patchloom/issues/1795) [#1796](https://github.com/patchloom/patchloom/issues/1796) [#1797](https://github.com/patchloom/patchloom/issues/1797)
* agent JSON honesty for no-op apply and related write paths ([#1816](https://github.com/patchloom/patchloom/issues/1816)) ([f378253](https://github.com/patchloom/patchloom/commit/f378253ba50fbfd6d0f7bd5bbaa20e09dde77f1d))
* agent JSON honesty for preview backup and multi-file jsonl ([#1815](https://github.com/patchloom/patchloom/issues/1815)) ([7ce6eba](https://github.com/patchloom/patchloom/commit/7ce6eba88ba697bf5d695d3351d98bd662b2d842))
* ast validate fails closed on unsupported or empty targets ([#1787](https://github.com/patchloom/patchloom/issues/1787)) ([84b74ef](https://github.com/patchloom/patchloom/commit/84b74efd98eca9fee8a685e30fa834d72b66f2d6))
* batch file.create preserves unquoted JSON content ([#1820](https://github.com/patchloom/patchloom/issues/1820)) ([18f414d](https://github.com/patchloom/patchloom/commit/18f414def64b6c211aff0d9cb9f743d04c4dd360))
* batch/tx replace if_exists soft-skips missing paths ([#1823](https://github.com/patchloom/patchloom/issues/1823)) ([302f02f](https://github.com/patchloom/patchloom/commit/302f02f6602b3ba286fc330e3e04315534722139))
* delete and rename JSON include backup_session ([#1817](https://github.com/patchloom/patchloom/issues/1817)) ([93504dc](https://github.com/patchloom/patchloom/commit/93504dc8d0354f90f6c1fc6cabaec6c35f4ed78f))
* expand newline escapes in batch file content ([#1821](https://github.com/patchloom/patchloom/issues/1821)) ([38d444a](https://github.com/patchloom/patchloom/commit/38d444a8f05cb6a69d4a373a90a28a440a91aa4f))
* fail closed on sole explicit binary replace/tidy target ([#1790](https://github.com/patchloom/patchloom/issues/1790)) ([99a71e4](https://github.com/patchloom/patchloom/commit/99a71e4f4e6fe0367048ed8916abde9c3127eb39))
* patch check reports would_change like apply preview ([#1818](https://github.com/patchloom/patchloom/issues/1818)) ([ebe9705](https://github.com/patchloom/patchloom/commit/ebe9705ba78e5a329caca55c50a60ac15f6438f0))
* reject append/prepend on binary (NUL) files ([#1789](https://github.com/patchloom/patchloom/issues/1789)) ([846e80b](https://github.com/patchloom/patchloom/commit/846e80b70a65794bd5460b8bc3b2d390d60fb6ef))
* reject create/rename when a path parent is a file ([#1785](https://github.com/patchloom/patchloom/issues/1785)) ([810f74f](https://github.com/patchloom/patchloom/commit/810f74f4e5ec33d6da1b10e1d78b40e4c918fe18))
* report applied:true in write --json after --apply ([#1788](https://github.com/patchloom/patchloom/issues/1788)) ([2625ec1](https://github.com/patchloom/patchloom/commit/2625ec16d2981f4e065cbb09d2b700015a70bfbf))
* search match_count counts all occurrences per line ([#1819](https://github.com/patchloom/patchloom/issues/1819)) ([a44e9a3](https://github.com/patchloom/patchloom/commit/a44e9a387a12feb2923da007d442634cd0d4ef5a))

## [0.15.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.14.0...patchloom-v0.15.0) (2026-07-16)


### Features

* mark edit/tx result types non_exhaustive for 0.15.0 ([#1744](https://github.com/patchloom/patchloom/issues/1744)) ([5be63f8](https://github.com/patchloom/patchloom/commit/5be63f80892f139cdc513e305c07e4d08df81622)), closes [#1735](https://github.com/patchloom/patchloom/issues/1735)


### Bug Fixes

* agent JSON honesty for search skipped and fuzzy refuse meta ([#1760](https://github.com/patchloom/patchloom/issues/1760)) ([aad6e64](https://github.com/patchloom/patchloom/commit/aad6e64f4843de2f01c1567c4e42d884e9e46291))
* agent-honest JSON, context anchors, batch suggestions ([#1766](https://github.com/patchloom/patchloom/issues/1766)) ([b608859](https://github.com/patchloom/patchloom/commit/b6088593d3b21ac07932f9463d48c4d363c82042))
* always put no_matches diagnostics in replace/search JSON error ([#1755](https://github.com/patchloom/patchloom/issues/1755)) ([e5750f4](https://github.com/patchloom/patchloom/commit/e5750f4c927354265719a895c836219a0af324a2))
* chain multi-hop file.rename in one plan ([#1743](https://github.com/patchloom/patchloom/issues/1743)) ([fe0e615](https://github.com/patchloom/patchloom/commit/fe0e615ee771493e0609863f6a31a2bb0f334208))
* **choco:** address Chocolatey moderation guidelines ([#1782](https://github.com/patchloom/patchloom/issues/1782)) ([25abab5](https://github.com/patchloom/patchloom/commit/25abab536b74597b6aae12345aec0f3e3e9a2628))
* CLI format_failed backup_session + directory invalid_input ([#1779](https://github.com/patchloom/patchloom/issues/1779)) ([20034ee](https://github.com/patchloom/patchloom/commit/20034eedf33502cea1d00f4be899302d56f37699))
* CLI replace error hints and word_boundary+fuzzy boundary honesty ([#1754](https://github.com/patchloom/patchloom/issues/1754)) ([5d7d4c7](https://github.com/patchloom/patchloom/commit/5d7d4c701158cc9ee88bb2e5d92d272ecc6aab4c))
* dedupe CLI and plan verify checks ([#1767](https://github.com/patchloom/patchloom/issues/1767)) ([dc15816](https://github.com/patchloom/patchloom/commit/dc15816520feefa087c0d750d93b4689e2a0b533))
* explain - as stdin; explicit missing paths in skipped ([#1781](https://github.com/patchloom/patchloom/issues/1781)) ([c5f3131](https://github.com/patchloom/patchloom/commit/c5f31315a55e6b5bb26ce0019270ee47489c0201))
* fail closed when replace context does not disambiguate ([#1765](https://github.com/patchloom/patchloom/issues/1765)) ([4d3d520](https://github.com/patchloom/patchloom/commit/4d3d5208b015293d3fb3e61aa4663cacd99e60e5))
* force rename hardlinks and TxOutput serde defaults ([#1746](https://github.com/patchloom/patchloom/issues/1746)) ([d22fbc3](https://github.com/patchloom/patchloom/commit/d22fbc328a4f7b0f3cb463604c993342180a3b7f))
* fuzzy fails closed when exact old is absent ([#1759](https://github.com/patchloom/patchloom/issues/1759)) ([0d46e85](https://github.com/patchloom/patchloom/commit/0d46e859772b817b174ccd0ccd2bb69eb81484ff))
* honor if_exists on min_fuzzy_score floor reject ([#1750](https://github.com/patchloom/patchloom/issues/1750)) ([4164fef](https://github.com/patchloom/patchloom/commit/4164fef10813f121ce475dbcbcd28a6c55b55e0b))
* honor require_change after min_fuzzy_score path reject ([#1748](https://github.com/patchloom/patchloom/issues/1748)) ([9b9c659](https://github.com/patchloom/patchloom/commit/9b9c65984a39d2e2a383174fe0d24855c83bc9ab))
* min fuzzy score on meta merge and glob success hint ([#1749](https://github.com/patchloom/patchloom/issues/1749)) ([2338c48](https://github.com/patchloom/patchloom/commit/2338c4897b5a7730f95430ad9a81095bd758cfa3))
* multi-file --nth out-of-range fails closed for all paths ([#1772](https://github.com/patchloom/patchloom/issues/1772)) ([a0d0c08](https://github.com/patchloom/patchloom/commit/a0d0c08be78ea51304879fa0cfc4741032b666b4))
* never walk .git when collecting files (tidy include_hidden) ([#1770](https://github.com/patchloom/patchloom/issues/1770)) ([5326ec4](https://github.com/patchloom/patchloom/commit/5326ec4ecf9f052a766efb7c2e4c3c9e64bba10f))
* preserve hardlinks for tx rename-then-edit plans ([#1742](https://github.com/patchloom/patchloom/issues/1742)) ([bf2cbbb](https://github.com/patchloom/patchloom/commit/bf2cbbbf1188829ef52624461d7f011e9530014f))
* preserve hardlinks in atomic_write when nlink &gt; 1 ([#1734](https://github.com/patchloom/patchloom/issues/1734)) ([b7bcb85](https://github.com/patchloom/patchloom/commit/b7bcb855fda698dd7c1238f03034b529901579a8))
* preserve hardlinks on plain text rename ([#1740](https://github.com/patchloom/patchloom/issues/1740)) ([52a3a37](https://github.com/patchloom/patchloom/commit/52a3a37cd1e0f80962d5a7d72cdd5e0bbd36b035))
* preserve hardlinks on plan/tx file.rename ([#1741](https://github.com/patchloom/patchloom/issues/1741)) ([cf64190](https://github.com/patchloom/patchloom/commit/cf641908a244f25227d3065a7cdeac90aca6621c)), closes [#1739](https://github.com/patchloom/patchloom/issues/1739)
* put error_kind and replace_hint on tx no_matches JSON ([#1753](https://github.com/patchloom/patchloom/issues/1753)) ([057a002](https://github.com/patchloom/patchloom/commit/057a0028d066f416f3a314943db1253b36c9eb26))
* read directory invalid_input + init --json report ([#1780](https://github.com/patchloom/patchloom/issues/1780)) ([cb76ec6](https://github.com/patchloom/patchloom/commit/cb76ec633c8d0eb712fb39eb62047bf10c1614df))
* reject --verify without ast feature instead of silent no-op ([#1763](https://github.com/patchloom/patchloom/issues/1763)) ([0478aa0](https://github.com/patchloom/patchloom/commit/0478aa0ac2bed8300b5634853052752a11d138ef))
* report applied changes on non-strict format/validate failure ([#1778](https://github.com/patchloom/patchloom/issues/1778)) ([a08f1b3](https://github.com/patchloom/patchloom/commit/a08f1b3a2a44c145e7fc5a7cea151b716b930fcc))
* report matched_text for fuzzy replace and document semantic check ([#1737](https://github.com/patchloom/patchloom/issues/1737)) ([72a8d29](https://github.com/patchloom/patchloom/commit/72a8d29722d5c7f3cd06c435e4801e8248829b25))
* report missing --files-from paths in replace JSON skipped ([#1757](https://github.com/patchloom/patchloom/issues/1757)) ([c524d4d](https://github.com/patchloom/patchloom/commit/c524d4d4469b35624077a7233eaa55c2d7e849ac))
* report nth out of range instead of false no-match ([#1768](https://github.com/patchloom/patchloom/issues/1768)) ([46ec98f](https://github.com/patchloom/patchloom/commit/46ec98f414125270b2c3f1d166e0fc596945b966))
* report refused fuzzy paths on multi-file partial apply ([#1761](https://github.com/patchloom/patchloom/issues/1761)) ([4cdc8df](https://github.com/patchloom/patchloom/commit/4cdc8df79d57ace08df08c1c670690cb946d48d5))
* search truncated honesty for count modes and agent docs ([#1775](https://github.com/patchloom/patchloom/issues/1775)) ([262d83a](https://github.com/patchloom/patchloom/commit/262d83a4be4b09622b8e245fc44e7313a0a6e07a))
* set error_kind no_matches for unknown undo --session ([#1776](https://github.com/patchloom/patchloom/issues/1776)) ([e0e6cf0](https://github.com/patchloom/patchloom/commit/e0e6cf000db7a4e8d38914b0d2713185b57c9910))
* set replace_hint when glob fuzzy floor rejects ([#1745](https://github.com/patchloom/patchloom/issues/1745)) ([e23eb43](https://github.com/patchloom/patchloom/commit/e23eb43c7682f357376d324290caf2c49fa0b68b))
* set truncated when search --max-results caps matches ([#1773](https://github.com/patchloom/patchloom/issues/1773)) ([e306273](https://github.com/patchloom/patchloom/commit/e306273a78243bd3c34afcc7c76c4db03047c037))
* skip MCP exact pre-validation when fuzzy or context set ([#1751](https://github.com/patchloom/patchloom/issues/1751)) ([a82a60d](https://github.com/patchloom/patchloom/commit/a82a60d2a99653b67e85025d5b8bf0ead6cb7809))
* surface replace_hint on glob require_change no-match ([#1752](https://github.com/patchloom/patchloom/issues/1752)) ([038f8f0](https://github.com/patchloom/patchloom/commit/038f8f0fa3b8a00df80232cdb551c549334ac1b6))
* surface soft replace no-match in multi-op refused[] ([#1774](https://github.com/patchloom/patchloom/issues/1774)) ([9bbe096](https://github.com/patchloom/patchloom/commit/9bbe09637073c91013e42655e80f03380a28abb7))
* treat empty JSON as {} for doc parse/set ([#1771](https://github.com/patchloom/patchloom/issues/1771)) ([27357ce](https://github.com/patchloom/patchloom/commit/27357cebe4cadf25d6fad9ecaa4a739ad52f7a14))
* unique_names verify catches cross-file symbol collisions ([#1764](https://github.com/patchloom/patchloom/issues/1764)) ([82560c7](https://github.com/patchloom/patchloom/commit/82560c76ed87773ecc20ab950e3cbff6120fd4fb))
* whole-line nth honesty (lines, range) and agent-rules ([#1769](https://github.com/patchloom/patchloom/issues/1769)) ([30d2de6](https://github.com/patchloom/patchloom/commit/30d2de67c2abf385687ee1ea80a0a18fcdb813f2))
* worst-case fuzzy score min and matched_text meta gate ([#1747](https://github.com/patchloom/patchloom/issues/1747)) ([1d3ecb5](https://github.com/patchloom/patchloom/commit/1d3ecb56148fd5c7dcd1485adfd041785c460716))
* wrap schema --format prompt under global --json ([#1777](https://github.com/patchloom/patchloom/issues/1777)) ([406ddff](https://github.com/patchloom/patchloom/commit/406ddff73b632e2da9a366e2c86da5e53156040f))

## [0.14.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.13.0...patchloom-v0.14.0) (2026-07-14)


### Features

* agent-host APIs (backup session, fuzzy floor, nested list, project rename, post-write) ([#1692](https://github.com/patchloom/patchloom/issues/1692)) ([c666842](https://github.com/patchloom/patchloom/commit/c666842cd4cb0bbbc411046f9560022734b27521)), closes [#1686](https://github.com/patchloom/patchloom/issues/1686) [#1687](https://github.com/patchloom/patchloom/issues/1687) [#1688](https://github.com/patchloom/patchloom/issues/1688) [#1689](https://github.com/patchloom/patchloom/issues/1689) [#1690](https://github.com/patchloom/patchloom/issues/1690)
* batch replace flags, doc predicate errors, md insert-after-section ([#1727](https://github.com/patchloom/patchloom/issues/1727)) ([e17e888](https://github.com/patchloom/patchloom/commit/e17e8880cd09909ee9ee6d03058ba3c478e2499e))
* Chocolatey package and release publish path ([#1714](https://github.com/patchloom/patchloom/issues/1714)) ([d96844e](https://github.com/patchloom/patchloom/commit/d96844e8ea316f18a9a801773cbcfdce45b6d77e))
* Scoop bucket and cargo-dist npm installer ([#1701](https://github.com/patchloom/patchloom/issues/1701)) ([b3bb18f](https://github.com/patchloom/patchloom/commit/b3bb18f0729e3fb5ea66329d390a07db9d25cf6b))
* similar_targets on CLI replace no-match JSON ([#1685](https://github.com/patchloom/patchloom/issues/1685)) ([32a0af5](https://github.com/patchloom/patchloom/commit/32a0af53d9435a4bf4a49fcb7d70f014dc2417f0))


### Bug Fixes

* accept compact md table-append rows ([#1716](https://github.com/patchloom/patchloom/issues/1716)) ([9966425](https://github.com/patchloom/patchloom/commit/9966425b6a1900efae9b672fbf244b2c4af760d4))
* add replace --min-fuzzy-score CLI flag for plan/MCP parity ([#1721](https://github.com/patchloom/patchloom/issues/1721)) ([ceae6ff](https://github.com/patchloom/patchloom/commit/ceae6ff740ac425ca4a1f75533c27104576567bc)), closes [#1720](https://github.com/patchloom/patchloom/issues/1720)
* clear CodeQL alerts in scoop manifest generator ([#1704](https://github.com/patchloom/patchloom/issues/1704)) ([4730a12](https://github.com/patchloom/patchloom/commit/4730a1284498e1927b5f4bcbc0ebfe8a7e327025)), closes [#962](https://github.com/patchloom/patchloom/issues/962)
* fail-closed min_fuzzy floor; document embedder-smoke ([#1700](https://github.com/patchloom/patchloom/issues/1700)) ([9b9d93e](https://github.com/patchloom/patchloom/commit/9b9d93e8bfb934622226f1ab34b6b9c62aa43a80))
* fuzzy token span, nested undo list, MCP key alias ([#1697](https://github.com/patchloom/patchloom/issues/1697)) ([b377055](https://github.com/patchloom/patchloom/commit/b377055c330c0a3f4b4a81dbf322b2060c3f639f)), closes [#1694](https://github.com/patchloom/patchloom/issues/1694) [#1695](https://github.com/patchloom/patchloom/issues/1695) [#1696](https://github.com/patchloom/patchloom/issues/1696)
* fuzzy token-like alignment and embedder smoke ([#1699](https://github.com/patchloom/patchloom/issues/1699)) ([0ffcc72](https://github.com/patchloom/patchloom/commit/0ffcc72fde0fb235b5219d89a8b8267cba56a5e9))
* label case-only renames as case-only, not binary ([#1723](https://github.com/patchloom/patchloom/issues/1723)) ([0c5f2bb](https://github.com/patchloom/patchloom/commit/0c5f2bb5e9b02ee1e3c5b39d1f1e9a90c349430d)), closes [#1722](https://github.com/patchloom/patchloom/issues/1722)
* multi-doc set error hint and insert_after_section coverage ([#1728](https://github.com/patchloom/patchloom/issues/1728)) ([e03c152](https://github.com/patchloom/patchloom/commit/e03c152ddb83ec4f5c48eb03887e64ed1d7874f4))
* post-write backup root, min_fuzzy validation, embedder docs ([#1693](https://github.com/patchloom/patchloom/issues/1693)) ([aca52b7](https://github.com/patchloom/patchloom/commit/aca52b781e26f0f5f6885afafaaa4c20b565232d))
* preserve --- separators when writing multi-document YAML ([#1719](https://github.com/patchloom/patchloom/issues/1719)) ([2e115ea](https://github.com/patchloom/patchloom/commit/2e115ea0d921c05882eb89178a4374b912dbf214))

## [0.13.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.12.0...patchloom-v0.13.0) (2026-07-13)


### Features

* LLM agent embedder API surfaces ([#1658](https://github.com/patchloom/patchloom/issues/1658)–[#1666](https://github.com/patchloom/patchloom/issues/1666)) ([#1667](https://github.com/patchloom/patchloom/issues/1667)) ([e413ec7](https://github.com/patchloom/patchloom/commit/e413ec784aa1383084481d44f961d3c2eb119f85)), closes [#1659](https://github.com/patchloom/patchloom/issues/1659) [#1660](https://github.com/patchloom/patchloom/issues/1660) [#1661](https://github.com/patchloom/patchloom/issues/1661) [#1662](https://github.com/patchloom/patchloom/issues/1662) [#1663](https://github.com/patchloom/patchloom/issues/1663) [#1664](https://github.com/patchloom/patchloom/issues/1664) [#1665](https://github.com/patchloom/patchloom/issues/1665)
* match honesty for tx/batch_replace + agent-rules undo docs ([#1676](https://github.com/patchloom/patchloom/issues/1676)) ([9ef792a](https://github.com/patchloom/patchloom/commit/9ef792a663a9d5441cd7e5398fa4a8af9640bd9a))
* match_mode rollup on multi-op content edits ([#1673](https://github.com/patchloom/patchloom/issues/1673)) ([ebbd458](https://github.com/patchloom/patchloom/commit/ebbd45825522908ebad04e27661035a1689ad35b))
* plan/tx fuzzy replace and match_mode JSON ([#1668](https://github.com/patchloom/patchloom/issues/1668) [#1669](https://github.com/patchloom/patchloom/issues/1669)) ([#1671](https://github.com/patchloom/patchloom/issues/1671)) ([8b3dde5](https://github.com/patchloom/patchloom/commit/8b3dde5e45faf67e87b0fbb661af05fd1d65b268))


### Bug Fixes

* agent embedder API follow-ups (fuzzy disk, FormatFailed, max_files) ([#1670](https://github.com/patchloom/patchloom/issues/1670)) ([64d046d](https://github.com/patchloom/patchloom/commit/64d046df99fc12d418095b60610b46c882a46eb0))
* CLI fuzzy match_mode from tx meta + docs ([#1677](https://github.com/patchloom/patchloom/issues/1677)) ([12df1c3](https://github.com/patchloom/patchloom/commit/12df1c335aadece3ea43f1bad9df88a06973ada8))
* EditResult match_mode and match_count from tx ([#1679](https://github.com/patchloom/patchloom/issues/1679)) ([03deb12](https://github.com/patchloom/patchloom/commit/03deb120512bbd0e4194eff3c73256226061921f))
* fuzzy/context replace parity for globs and directories ([#1672](https://github.com/patchloom/patchloom/issues/1672)) ([e14840c](https://github.com/patchloom/patchloom/commit/e14840cc9ffc734456bfd47ee33a4bb00328bfae))
* match_mode worst-case rollup parity across surfaces ([#1681](https://github.com/patchloom/patchloom/issues/1681)) ([17dd323](https://github.com/patchloom/patchloom/commit/17dd323660e7147f52b552eb7b803dd30693cc53))
* MCP replace honesty from engine match meta ([#1682](https://github.com/patchloom/patchloom/issues/1682)) ([f122add](https://github.com/patchloom/patchloom/commit/f122add27c83da701d2db36ed2db167912bb6188))
* tidy JSON emit and check-fast README accuracy ([#1656](https://github.com/patchloom/patchloom/issues/1656)) ([66bc9c0](https://github.com/patchloom/patchloom/commit/66bc9c00b3a879bea1b32af0671c38398aed5bda))

## [0.12.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.11.0...patchloom-v0.12.0) (2026-07-11)


### Features

* **api:** LLM agent embedder surface (require_change, AST mutators, shell tokens, batch rename) ([#1497](https://github.com/patchloom/patchloom/issues/1497)) ([afd19b2](https://github.com/patchloom/patchloom/commit/afd19b215b2122d721fbff65f323a265ae8a05cf)), closes [#1492](https://github.com/patchloom/patchloom/issues/1492) [#1493](https://github.com/patchloom/patchloom/issues/1493) [#1494](https://github.com/patchloom/patchloom/issues/1494) [#1495](https://github.com/patchloom/patchloom/issues/1495)
* **api:** crate-root apply_content_edits_to_file re-export ([#1512](https://github.com/patchloom/patchloom/issues/1512)) ([1604d2e](https://github.com/patchloom/patchloom/commit/1604d2e3328bfa84d07aea76a35cedd634c163c9))
* **cli:** identity JSON flag and GNU --name=value option peeling ([#1543](https://github.com/patchloom/patchloom/issues/1543)) ([8615bb9](https://github.com/patchloom/patchloom/commit/8615bb994baa3f6b9f8eb197bc33b9a5a7d15070))
* **cli:** replace --command-position and --require-change ([#1523](https://github.com/patchloom/patchloom/issues/1523)) ([0c53415](https://github.com/patchloom/patchloom/commit/0c53415c224a9fe455552ffc311797918064f7de))
* **mcp:** batch_replace require_change and command_position ([#1522](https://github.com/patchloom/patchloom/issues/1522)) ([0c1ac20](https://github.com/patchloom/patchloom/commit/0c1ac20861915dd037b402ac10a79aeb2b281842))
* peel runit/daemontools/s6 wrappers in command_position ([#1646](https://github.com/patchloom/patchloom/issues/1646)) ([575e568](https://github.com/patchloom/patchloom/commit/575e5685bd0068b9146f352f1f04a71ffa7f58a0))
* **plan:** accept ops as alias for operations ([#1578](https://github.com/patchloom/patchloom/issues/1578)) ([fe21341](https://github.com/patchloom/patchloom/commit/fe21341688d4d2bf81d44157a7fb38376a72f6ad))
* **plan:** require_change and command_position on replace ([#1516](https://github.com/patchloom/patchloom/issues/1516)) ([774628e](https://github.com/patchloom/patchloom/commit/774628ee591d68f56542e5ecdad7b1dea895588e))
* **replace:** peel busybox multicall applets in command_position ([#1533](https://github.com/patchloom/patchloom/issues/1533)) ([fc2125f](https://github.com/patchloom/patchloom/commit/fc2125fe16dbd5770e003b4e2e8a08968548b06b))
* **replace:** peel flock/chroot/runuser wrappers in command_position ([#1528](https://github.com/patchloom/patchloom/issues/1528)) ([e4864d2](https://github.com/patchloom/patchloom/commit/e4864d23dfb2a98c0b474ed5dda9d4a3fece4bcb))
* **replace:** peel setsid in command_position; docs CLI surface ([#1527](https://github.com/patchloom/patchloom/issues/1527)) ([465e201](https://github.com/patchloom/patchloom/commit/465e201756c0d261e12b15cea6b77b7fc483268e))


### Bug Fixes

* address GitHub AI findings (tx serialize, tidy tests) ([#1650](https://github.com/patchloom/patchloom/issues/1650)) ([86369b1](https://github.com/patchloom/patchloom/commit/86369b1d470f11ab6f6b2c5a955f111029beedca))
* **api:** command_position multi-line wrappers and timeout/nice peel ([#1511](https://github.com/patchloom/patchloom/issues/1511)) ([6b813a6](https://github.com/patchloom/patchloom/commit/6b813a69ce3face96103f35158e1d4046e51de74))
* **api:** content_edits match_count, shell flags; docs for 0.12.0 ([#1506](https://github.com/patchloom/patchloom/issues/1506)) ([e1c69e8](https://github.com/patchloom/patchloom/commit/e1c69e8b9ede4d097c81c36c53faaf31c93e6c80))
* **api:** fail closed on invalid search regex ([#1621](https://github.com/patchloom/patchloom/issues/1621)) ([d0c31d6](https://github.com/patchloom/patchloom/commit/d0c31d664a3270e1f2e5f593ae86d3fefb0bc234))
* **api:** peel eval/source for command_position ([#1514](https://github.com/patchloom/patchloom/issues/1514)) ([9d65bf9](https://github.com/patchloom/patchloom/commit/9d65bf952bb5343b47071e2f86bcb4e3a0adbcc6))
* **api:** peel exit typed errors in edit_error_kind ([#1620](https://github.com/patchloom/patchloom/issues/1620)) ([cea5313](https://github.com/patchloom/patchloom/commit/cea5313beed1675bce0f9f6553d3fdcaf86b2735))
* **api:** peel IO not_found in edit_error_kind ([#1641](https://github.com/patchloom/patchloom/issues/1641)) ([487243c](https://github.com/patchloom/patchloom/commit/487243c55eedb6ced000064951b1789015746bf6))
* **api:** peel sudo -u USER for command_position ([#1509](https://github.com/patchloom/patchloom/issues/1509)) ([e86ab87](https://github.com/patchloom/patchloom/commit/e86ab87451bf2bc15da5e8d1692fc5c15d71ad8e))
* **api:** real path in apply_content_edits_to_file diff headers ([#1502](https://github.com/patchloom/patchloom/issues/1502)) ([e90dc9b](https://github.com/patchloom/patchloom/commit/e90dc9b83e20b317ad804278a72572b1214fcf1a)), closes [#1500](https://github.com/patchloom/patchloom/issues/1500)
* **api:** type AST insert/wrap/reorder and plan filter errors ([#1605](https://github.com/patchloom/patchloom/issues/1605)) ([7591087](https://github.com/patchloom/patchloom/commit/7591087a8877ed97155397a38237e572885557f7))
* **api:** type replace/wrap validation and empty patch ([#1606](https://github.com/patchloom/patchloom/issues/1606)) ([da5d3dc](https://github.com/patchloom/patchloom/commit/da5d3dcb5bf6469eaf03f2d066517367d718eb25))
* **ast:** missing paths preserve NotFound for error_kind ([#1603](https://github.com/patchloom/patchloom/issues/1603)) ([f75d0ab](https://github.com/patchloom/patchloom/commit/f75d0ab2c852879207e2323f7b117cec5dbf0ca7))
* **ast:** preserve body gap when rewriting function signatures ([#1504](https://github.com/patchloom/patchloom/issues/1504)) ([f20123e](https://github.com/patchloom/patchloom/commit/f20123e5c685a3e7264b1a5e129d74dae32741ba)), closes [#1503](https://github.com/patchloom/patchloom/issues/1503)
* **batch:** parse line errors are typed ParseErrorError ([#1608](https://github.com/patchloom/patchloom/issues/1608)) ([e0b682b](https://github.com/patchloom/patchloom/commit/e0b682b920247a31706efab7e7a28e41ce4ec8ec))
* **cli:** --contain JSON error_kind invalid_input ([#1576](https://github.com/patchloom/patchloom/issues/1576)) ([d5b9835](https://github.com/patchloom/patchloom/commit/d5b983538f7643f8c575ad86adabd9f427d7b253))
* **cli:** --cwd missing or non-dir is invalid_input ([#1599](https://github.com/patchloom/patchloom/issues/1599)) ([be49c4f](https://github.com/patchloom/patchloom/commit/be49c4f879e1055118a0dabfe6148b0470a89a1a))
* **cli:** batch parse_error error_kind with exit 4 ([#1570](https://github.com/patchloom/patchloom/issues/1570)) ([867c174](https://github.com/patchloom/patchloom/commit/867c174e6c57021c8f65bde1b010fc90fa8c3f21))
* **cli:** compact clap usage messages under JSON ([#1577](https://github.com/patchloom/patchloom/issues/1577)) ([b24d102](https://github.com/patchloom/patchloom/commit/b24d102d4210ad9d21be4266d1cdaaf96b52613d))
* **cli:** doc type_error error_kind and wrapper docs ([#1560](https://github.com/patchloom/patchloom/issues/1560)) ([c379c6e](https://github.com/patchloom/patchloom/commit/c379c6ec99210b654ad68994e438e33866965316))
* **cli:** emit error_kind no_matches on doc/md/AST JSON exits ([#1550](https://github.com/patchloom/patchloom/issues/1550)) ([8786cfc](https://github.com/patchloom/patchloom/commit/8786cfcb79097037cc79ea54d8833300d80748e8))
* **cli:** empty paths and unsupported init shell are invalid_input ([#1600](https://github.com/patchloom/patchloom/issues/1600)) ([32771da](https://github.com/patchloom/patchloom/commit/32771da6c584fef6d1354aada71e4c39b628d676))
* **cli:** error_kind on file op validation failures ([#1562](https://github.com/patchloom/patchloom/issues/1562)) ([15b07ec](https://github.com/patchloom/patchloom/commit/15b07ecbdddfeaad9748f4167ed11fc74caecc27))
* **cli:** explain parse_error error_kind and exit 4 ([#1573](https://github.com/patchloom/patchloom/issues/1573)) ([4d83f92](https://github.com/patchloom/patchloom/commit/4d83f924cf14e4b12c0e686f3858886ce4ad978b))
* **cli:** files-from all-missing targets return not_found ([#1582](https://github.com/patchloom/patchloom/issues/1582)) ([eca3920](https://github.com/patchloom/patchloom/commit/eca3920037f81d428906d43ff967452788595441))
* **cli:** identity replace is success, not no matches ([#1530](https://github.com/patchloom/patchloom/issues/1530)) ([81d19e6](https://github.com/patchloom/patchloom/commit/81d19e6e2906adb202731701c3ef193693ca12f0))
* **cli:** JSON usage errors and replace empty-pattern wording ([#1575](https://github.com/patchloom/patchloom/issues/1575)) ([0085b12](https://github.com/patchloom/patchloom/commit/0085b12e4b378c2ae07e741ee22e47232568aa42))
* **cli:** map clap usage errors to exit 1 not 2 ([#1574](https://github.com/patchloom/patchloom/issues/1574)) ([7ebeccc](https://github.com/patchloom/patchloom/commit/7ebeccc4c20cec68d42798998331223a532cc329))
* **cli:** map engine IO NotFound to JSON not_found ([#1584](https://github.com/patchloom/patchloom/issues/1584)) ([eb0e113](https://github.com/patchloom/patchloom/commit/eb0e113dada64a56eb5f79a6e1c8ceb6e69bbe0f))
* **cli:** md validation JSON invalid_input error_kind ([#1567](https://github.com/patchloom/patchloom/issues/1567)) ([12feea3](https://github.com/patchloom/patchloom/commit/12feea3be421626d19d5c11fb8760631127f8aab))
* **cli:** missing path roots return not_found ([#1581](https://github.com/patchloom/patchloom/issues/1581)) ([1039ffe](https://github.com/patchloom/patchloom/commit/1039ffe67a5dcf688d5ef3a5596f4bb2992edb17))
* **cli:** more JSON error_kind for read, status, doc, AST ([#1569](https://github.com/patchloom/patchloom/issues/1569)) ([a188089](https://github.com/patchloom/patchloom/commit/a188089064a75bf2725928dfafa247bb3a7fb9fb))
* **cli:** patch IO and binary rename invalid_input error_kind ([#1571](https://github.com/patchloom/patchloom/issues/1571)) ([606db63](https://github.com/patchloom/patchloom/commit/606db632985e1dbe133dce07d77fe7825650a798))
* **cli:** replace validation JSON invalid_input error_kind ([#1568](https://github.com/patchloom/patchloom/issues/1568)) ([af9bf59](https://github.com/patchloom/patchloom/commit/af9bf59334f4430782fb7b6560d6c371234f1251))
* **cli:** search validation JSON invalid_input error_kind ([#1566](https://github.com/patchloom/patchloom/issues/1566)) ([5f6bec1](https://github.com/patchloom/patchloom/commit/5f6bec1d55192dda89dd54523294d3e656aa65b4))
* **cli:** set error_kind on patch --json parse/stale/conflict ([#1551](https://github.com/patchloom/patchloom/issues/1551)) ([e9ac6a6](https://github.com/patchloom/patchloom/commit/e9ac6a604ffc13a5543a39ade2501373ff22714f))
* **cli:** set error_kind on replace --json no_matches/ambiguous ([#1548](https://github.com/patchloom/patchloom/issues/1548)) ([c61e44c](https://github.com/patchloom/patchloom/commit/c61e44c3377b350a54b514abd9bd890a285ff8e6))
* **cli:** set error_kind on search --json no_matches ([#1549](https://github.com/patchloom/patchloom/issues/1549)) ([fc8ab51](https://github.com/patchloom/patchloom/commit/fc8ab5141099a49aac7d3a6d0bb73e37ac81f7f5))
* **cli:** tidy dual-flag invalid_input error_kind ([#1564](https://github.com/patchloom/patchloom/issues/1564)) ([1587713](https://github.com/patchloom/patchloom/commit/1587713988ea001d97886cdef7c4917ac7109886))
* **cli:** type doc merge, status, and AST grammar errors ([#1607](https://github.com/patchloom/patchloom/issues/1607)) ([2947c95](https://github.com/patchloom/patchloom/commit/2947c95131f85e4b00c5aafa7bd1f1a2e7b9dddc))
* **cli:** type more AST, plan, and write-policy errors ([#1609](https://github.com/patchloom/patchloom/issues/1609)) ([67f6a94](https://github.com/patchloom/patchloom/commit/67f6a949d2a4878a9aab2ce1fd7ae37310407c92))
* **cli:** type post-write --format failures as format_failed ([#1626](https://github.com/patchloom/patchloom/issues/1626)) ([e2ee085](https://github.com/patchloom/patchloom/commit/e2ee085a6d3438cc04dae555fd6c78e7c8cb5d68))
* **cli:** typed JSON dispatch errors and more shell wrappers ([#1561](https://github.com/patchloom/patchloom/issues/1561)) ([5f4766c](https://github.com/patchloom/patchloom/commit/5f4766cc1207f9cec817fe79fad63fce1fa2baed))
* **doc:** malformed documents exit 4 with parse_error ([#1595](https://github.com/patchloom/patchloom/issues/1595)) ([aa23fd3](https://github.com/patchloom/patchloom/commit/aa23fd31a5ad9e068df300fc3ecf33a7f91c1f27))
* **doc:** more selector type mismatches are type_error ([#1592](https://github.com/patchloom/patchloom/issues/1592)) ([358f024](https://github.com/patchloom/patchloom/commit/358f0248c611c3c42def7f619b67a189cd4d86ab))
* **doc:** preserve format_failed error_kind on post-write format ([#1634](https://github.com/patchloom/patchloom/issues/1634)) ([21c81b6](https://github.com/patchloom/patchloom/commit/21c81b67c5997c74aa3f3b6007800b1dae8bac25))
* **doc:** type navigate selector mistakes for agents ([#1601](https://github.com/patchloom/patchloom/issues/1601)) ([4f00d1d](https://github.com/patchloom/patchloom/commit/4f00d1d79104470906ec46f5584bf56f76fede1d))
* **doc:** type remaining navigate ok_or_else errors ([#1602](https://github.com/patchloom/patchloom/issues/1602)) ([2ea1a7b](https://github.com/patchloom/patchloom/commit/2ea1a7bd96dd83d9c27f74c6b7746ef7aef256d4))
* **doc:** type YAML multiline string escape failures ([#1619](https://github.com/patchloom/patchloom/issues/1619)) ([fcb8f81](https://github.com/patchloom/patchloom/commit/fcb8f8197c8e0c2c824ebf8a6bd2cb17b25ba4c9))
* **doc:** type YAML/TOML preserve-path serialize and re-parse errors ([#1618](https://github.com/patchloom/patchloom/issues/1618)) ([2138c87](https://github.com/patchloom/patchloom/commit/2138c87e9b8e953562b23b8466ef165b466105ef))
* fail-closed structured JSON on serialize error ([#1652](https://github.com/patchloom/patchloom/issues/1652)) ([378c687](https://github.com/patchloom/patchloom/commit/378c687c630d140427a14db69740ce4bdd6a928e))
* **read:** parse_line_range raises InvalidInputError ([#1604](https://github.com/patchloom/patchloom/issues/1604)) ([c879b55](https://github.com/patchloom/patchloom/commit/c879b55424a8da40b7f600b71901c227c7b7d172))
* **search:** assert-count JSON error_kind changes_detected ([#1648](https://github.com/patchloom/patchloom/issues/1648)) ([27867eb](https://github.com/patchloom/patchloom/commit/27867eb5ff72a218ede818b15dbdc4c89e8f8fd7))
* **search:** type invalid regex as invalid_input ([#1622](https://github.com/patchloom/patchloom/issues/1622)) ([c01a52c](https://github.com/patchloom/patchloom/commit/c01a52cfb4cbf0ace970d337bdb460c1be63a4fc))
* shell container wrappers and undo JSON error_kind ([#1559](https://github.com/patchloom/patchloom/issues/1559)) ([9d3092d](https://github.com/patchloom/patchloom/commit/9d3092d2348a97688af61377f0a878c03a4e08a3))
* **shell_token:** peel CI isolation and priority wrappers ([#1547](https://github.com/patchloom/patchloom/issues/1547)) ([c7aa0fb](https://github.com/patchloom/patchloom/commit/c7aa0fb64cdb1de651f5e591feb3c8ce17777d17))
* **shell_token:** peel env --chdir; note env --unset in RELEASE_NOTES ([#1545](https://github.com/patchloom/patchloom/issues/1545)) ([85e0b54](https://github.com/patchloom/patchloom/commit/85e0b54b48b65063db4012aac6fc427db6786924))
* **shell_token:** peel env --unset; docs identity JSON ([#1544](https://github.com/patchloom/patchloom/issues/1544)) ([8a8472d](https://github.com/patchloom/patchloom/commit/8a8472d365540be78de5a0726038f578c107f095))
* **shell_token:** peel timeout --kill-after stacked durations ([#1546](https://github.com/patchloom/patchloom/issues/1546)) ([42b2c54](https://github.com/patchloom/patchloom/commit/42b2c54370e6e9d802ea04d82569e8e0b94bd0c2))
* **shell_token:** peel unit/sandbox and run0 wrappers ([#1557](https://github.com/patchloom/patchloom/issues/1557)) ([d97d9a8](https://github.com/patchloom/patchloom/commit/d97d9a8a139a5e0322aebd73db2e04c920da3ed4))
* **tx:** AST extract already_exists and rewrite invalid_input ([#1596](https://github.com/patchloom/patchloom/issues/1596)) ([43bce76](https://github.com/patchloom/patchloom/commit/43bce76ac23b80ab58f044cd0044207f98205ccb))
* **tx:** create/rename conflicts set already_exists ([#1587](https://github.com/patchloom/patchloom/issues/1587)) ([81423e1](https://github.com/patchloom/patchloom/commit/81423e1330537c0a52504abf82f5cf58ad9013b4))
* **tx:** doc type mismatches set type_error ([#1590](https://github.com/patchloom/patchloom/issues/1590)) ([7e650b9](https://github.com/patchloom/patchloom/commit/7e650b957e80ee41539e99affb23f99ec6c05109))
* **tx:** doc.delete_where non-array is type_error ([#1591](https://github.com/patchloom/patchloom/issues/1591)) ([e48dbc1](https://github.com/patchloom/patchloom/commit/e48dbc1e67e36c277f3f3f2981aaa6e527eb89eb))
* **tx:** file append/prepend/delete missing are not_found ([#1586](https://github.com/patchloom/patchloom/issues/1586)) ([3da370e](https://github.com/patchloom/patchloom/commit/3da370e03edeb871a2b40307f657e6afa986eee3))
* **tx:** invalid_input for runtime flags and doc extensions ([#1594](https://github.com/patchloom/patchloom/issues/1594)) ([9077014](https://github.com/patchloom/patchloom/commit/907701434d3521a4b8d62d848c965bc0a2262420))
* **tx:** map IO NotFound to error_kind not_found ([#1585](https://github.com/patchloom/patchloom/issues/1585)) ([69ed612](https://github.com/patchloom/patchloom/commit/69ed612e1666763ff7813532c8c4ff5eb46b90a4))
* **tx:** mid-plan delete is not_found; contain escapes invalid_input ([#1597](https://github.com/patchloom/patchloom/issues/1597)) ([070f8ff](https://github.com/patchloom/patchloom/commit/070f8ff790e0e34acbda8e9f93ddf7b11bcd52a2))
* **tx:** non-file targets invalid_input; path_err keeps NotFound ([#1588](https://github.com/patchloom/patchloom/issues/1588)) ([909e478](https://github.com/patchloom/patchloom/commit/909e478ee30005ba06757f888e3bd4b013ea8d4b))
* **tx:** patch.apply merge conflicts exit 8 with conflicts kind ([#1593](https://github.com/patchloom/patchloom/issues/1593)) ([cdf73f4](https://github.com/patchloom/patchloom/commit/cdf73f4055721e600453774e6975fa319f161262))
* **tx:** preview JSON status is changes_detected ([#1649](https://github.com/patchloom/patchloom/issues/1649)) ([82206fa](https://github.com/patchloom/patchloom/commit/82206faba2bf60734da05c05922ef60ba993c37f))
* **tx:** search assert_count mismatch is changes_detected ([#1598](https://github.com/patchloom/patchloom/issues/1598)) ([9bf52ac](https://github.com/patchloom/patchloom/commit/9bf52acd433e9b7864a6f2010713350c2d77959b))
* **tx:** unique and require_change map to exit 5/3 ([#1539](https://github.com/patchloom/patchloom/issues/1539)) ([504fd7d](https://github.com/patchloom/patchloom/commit/504fd7db9a7c16e36db83801beb2c124c0b0acb4))
* verify attr filter and fail-closed JSON formatters ([#1653](https://github.com/patchloom/patchloom/issues/1653)) ([973a714](https://github.com/patchloom/patchloom/commit/973a7143ab8ac8d23c2f0d85d4339a5166938bf1))


### Performance Improvements

* **ast:** parallelize multi-file rename match pre-scan ([#1612](https://github.com/patchloom/patchloom/issues/1612)) ([5bcfd74](https://github.com/patchloom/patchloom/commit/5bcfd74dbdcc17b2fc44649710e3ae307a8baa23))
* **ast:** parallelize reverse deps project scan ([#1613](https://github.com/patchloom/patchloom/issues/1613)) ([a180762](https://github.com/patchloom/patchloom/commit/a180762aa8dad1a98931a536163d20f559cd429f))
* **mcp:** parallelize multi-file AST rename pre-scan ([#1614](https://github.com/patchloom/patchloom/issues/1614)) ([cbc0624](https://github.com/patchloom/patchloom/commit/cbc062459a3e824094266392b31fd25a7ecfb856))

## [0.11.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.10.0...patchloom-v0.11.0) (2026-07-09)


### Features

* library embedder gaps for LLM agents ([#1459](https://github.com/patchloom/patchloom/issues/1459)) ([#1461](https://github.com/patchloom/patchloom/issues/1461)) ([37d4573](https://github.com/patchloom/patchloom/commit/37d457373af009d293653a7440c23c860d923e7a))


### Bug Fixes

* accept singular file alias on batch_replace and batch_tidy ([#1471](https://github.com/patchloom/patchloom/issues/1471)) ([15ace34](https://github.com/patchloom/patchloom/commit/15ace34ebe97bfcf21345f807d3f6ab2f43a8b61))
* batch unknown-op suggestions and deny.toml licenses ([#1483](https://github.com/patchloom/patchloom/issues/1483)) ([b61dde5](https://github.com/patchloom/patchloom/commit/b61dde51d653385006d0c174906ac76db499b2d7))
* enforce --contain on ast list/deps/map/diff ([#1456](https://github.com/patchloom/patchloom/issues/1456)) ([feeace7](https://github.com/patchloom/patchloom/commit/feeace75e41c259ccb259fdb3dcfde3e971f73e0))
* files-from no-match scope + concurrent inventory ([#1476](https://github.com/patchloom/patchloom/issues/1476)) ([3160c62](https://github.com/patchloom/patchloom/commit/3160c622e8a9f92313327ee361833d01efab3565))
* honor contained plan.cwd in MCP execute_plan ([#1466](https://github.com/patchloom/patchloom/issues/1466)) ([7d4691f](https://github.com/patchloom/patchloom/commit/7d4691fe87cfb080c2cd9f5353a810440e6bb98f))
* map AST/md/doc no-match in tx to exit 3 with detail ([#1462](https://github.com/patchloom/patchloom/issues/1462)) ([db9ddb7](https://github.com/patchloom/patchloom/commit/db9ddb77c91884dab1311a2b7da05ed7b7fccb84))
* MPI cycle improve (regex, lychee 5xx, yaml escape) ([#1487](https://github.com/patchloom/patchloom/issues/1487)) ([8a48e06](https://github.com/patchloom/patchloom/commit/8a48e063e188cf32de1af9e6f28b00bbdec2a1b3))
* normalize absolute paths in unified-diff headers ([#1481](https://github.com/patchloom/patchloom/issues/1481)) ([44cb0e6](https://github.com/patchloom/patchloom/commit/44cb0e6943a3ac112abbdb3b9d89a30fd9f4fe51))
* omit .patchloom backups from status output ([#1478](https://github.com/patchloom/patchloom/issues/1478)) ([bd71231](https://github.com/patchloom/patchloom/commit/bd712316bb21e847ae9bac6599e8a500c2a6016e))
* preserve NoMatchError through error chain wrapping ([#1464](https://github.com/patchloom/patchloom/issues/1464)) ([9b6b519](https://github.com/patchloom/patchloom/commit/9b6b5196a9a92b256c62c1e43508435416e5c30f))
* reject empty and whitespace-only path arguments ([#1460](https://github.com/patchloom/patchloom/issues/1460)) ([cee8c66](https://github.com/patchloom/patchloom/commit/cee8c66ae305250a200a4e85a799ec67e503b866))
* reject empty/whitespace path alias and plan.cwd on MCP ([#1472](https://github.com/patchloom/patchloom/issues/1472)) ([b3aac77](https://github.com/patchloom/patchloom/commit/b3aac771f7f8596ec6fc6f5f9a0cd1354da1eb2c))
* search_files path alias and AST concurrent-write guidance ([#1469](https://github.com/patchloom/patchloom/issues/1469)) ([d6f8510](https://github.com/patchloom/patchloom/commit/d6f8510413e5a560784c29e6a261020a3c7eb224))
* strip all leading slashes in diff header paths ([#1482](https://github.com/patchloom/patchloom/issues/1482)) ([6bb64d6](https://github.com/patchloom/patchloom/commit/6bb64d6ada9f0af9488608102ae2c5fa7c6a93a5)), closes [#1480](https://github.com/patchloom/patchloom/issues/1480)

## [0.10.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.9.0...patchloom-v0.10.0) (2026-07-07)


### Features

* add --contain for optional CLI workspace path guarding ([#1407](https://github.com/patchloom/patchloom/issues/1407)) ([4a088a4](https://github.com/patchloom/patchloom/commit/4a088a45c5cc1c4c1bf6a94613843ec37d070048))
* MCP/tx doc delete mutation summary (changed/removed) ([#1441](https://github.com/patchloom/patchloom/issues/1441)) ([7eb321f](https://github.com/patchloom/patchloom/commit/7eb321f6f4affd14c71cc00e28988d1c55520213)), closes [#1439](https://github.com/patchloom/patchloom/issues/1439)
* post-rewrite follow-ups (MCP meta, EngineContext, break shims) ([#1387](https://github.com/patchloom/patchloom/issues/1387)) ([43ed437](https://github.com/patchloom/patchloom/commit/43ed437bc4f3711ac7d05e1e880610238f4a42bb)), closes [#1383](https://github.com/patchloom/patchloom/issues/1383) [#1384](https://github.com/patchloom/patchloom/issues/1384) [#1385](https://github.com/patchloom/patchloom/issues/1385) [#1386](https://github.com/patchloom/patchloom/issues/1386) [#1382](https://github.com/patchloom/patchloom/issues/1382)


### Bug Fixes

* --contain AllowIfContained, stdin files-from errors, meta tests ([#1452](https://github.com/patchloom/patchloom/issues/1452)) ([fff5a5e](https://github.com/patchloom/patchloom/commit/fff5a5ec8f2988c678cea3ef0823c8a15ca5ac96)), closes [#1449](https://github.com/patchloom/patchloom/issues/1449) [#1450](https://github.com/patchloom/patchloom/issues/1450) [#1451](https://github.com/patchloom/patchloom/issues/1451)
* --files-from under --cwd; contain before append exists-check ([#1419](https://github.com/patchloom/patchloom/issues/1419)) ([42aa936](https://github.com/patchloom/patchloom/commit/42aa9367c90b6ee08aa0e123f59413dc0da44610))
* accept "command" as alias for "cmd" in tx format/validate steps ([#1323](https://github.com/patchloom/patchloom/issues/1323)) ([d515bc0](https://github.com/patchloom/patchloom/commit/d515bc0244048fb5099c9ab007ebc31e52b0c4dd))
* accept value= predicate for scalar doc delete-where ([#1425](https://github.com/patchloom/patchloom/issues/1425)) ([7cc3e08](https://github.com/patchloom/patchloom/commit/7cc3e0884f693013b980a0f1d81364daa117378c))
* add test-library-hygiene to make check and fix CONTRIBUTING.md stale reference ([#1364](https://github.com/patchloom/patchloom/issues/1364)) ([d0b93e3](https://github.com/patchloom/patchloom/commit/d0b93e3987736f379db88a8da431e77a7d38f96c))
* agent-friendly replace aliases and patch - stdin ([#1423](https://github.com/patchloom/patchloom/issues/1423)) ([2154174](https://github.com/patchloom/patchloom/commit/2154174605296fb1e569c7d4e5a57f60bc379c64))
* agent-rules --json now emits structured JSON output ([#1322](https://github.com/patchloom/patchloom/issues/1322)) ([92ef0fd](https://github.com/patchloom/patchloom/commit/92ef0fd6692e8ad35b68c90c9320386b52083569))
* apply --contain to meta-input paths (plans, ops, files-from) ([#1447](https://github.com/patchloom/patchloom/issues/1447)) ([b1ed678](https://github.com/patchloom/patchloom/commit/b1ed67855a3049193b6494116f30ebaaae257faa))
* ast and doc commands emit JSON on no-match paths ([#1321](https://github.com/patchloom/patchloom/issues/1321)) ([f2ae6df](https://github.com/patchloom/patchloom/commit/f2ae6df6a4ee20f4538a5b760d9a3c7b35c4f499))
* ast read and md dedupe-headings exit code consistency ([#1347](https://github.com/patchloom/patchloom/issues/1347)) ([86aa80a](https://github.com/patchloom/patchloom/commit/86aa80aae1f769d0cff09ce670569161d7a73a8c))
* ast rename NoMatchError handler, dedup run_context_replace, add integration tests ([#1335](https://github.com/patchloom/patchloom/issues/1335)) ([83aace4](https://github.com/patchloom/patchloom/commit/83aace4352d44235c7e2112d4350fea7a5f8a20d))
* bounded regex compilation, ast quiet/JSON guards, error-path tests ([#1357](https://github.com/patchloom/patchloom/issues/1357)) ([55aa095](https://github.com/patchloom/patchloom/commit/55aa0957da0554fc7d144c02b5766ff55421ced5))
* box plan validation errors and strengthen verify/explain asserts ([#1403](https://github.com/patchloom/patchloom/issues/1403)) ([6225faf](https://github.com/patchloom/patchloom/commit/6225faf04cadafde511af6f1bc97af0d36a0deb4))
* bump crossbeam-epoch for RUSTSEC-2026-0204 ([#1438](https://github.com/patchloom/patchloom/issues/1438)) ([c34ba23](https://github.com/patchloom/patchloom/commit/c34ba231f8623f5610551ad0df70df47fe9b741d))
* clarify doc.update uses selector predicates, not --where ([#1431](https://github.com/patchloom/patchloom/issues/1431)) ([1664b32](https://github.com/patchloom/patchloom/commit/1664b328cf5a09951bc705d3d855e5bd979fce22))
* close PathGuard containment gaps in PatchApply and glob-replace ([#1367](https://github.com/patchloom/patchloom/issues/1367)) ([49057d8](https://github.com/patchloom/patchloom/commit/49057d86faaf506b326c410c719b9c7c9f3676d7)), closes [#1363](https://github.com/patchloom/patchloom/issues/1363) [#1361](https://github.com/patchloom/patchloom/issues/1361)
* complete CLI --contain for all write paths ([#1410](https://github.com/patchloom/patchloom/issues/1410)) ([7a242fe](https://github.com/patchloom/patchloom/commit/7a242fe1edafcd26916d8a98bd5427cf85f65610))
* context-based replace now respects --json/--jsonl flags ([#1317](https://github.com/patchloom/patchloom/issues/1317)) ([c689b88](https://github.com/patchloom/patchloom/commit/c689b88e5ccae5aba7335b8ea265f460c5fee48b))
* context-replace emits ok:false on no-match and guards stderr ([#1365](https://github.com/patchloom/patchloom/issues/1365)) ([02f6148](https://github.com/patchloom/patchloom/commit/02f61480a80f279f9a0ae7f85502d48f7d0a51d7))
* correct JSON ok field semantics and assertion quality ([#1360](https://github.com/patchloom/patchloom/issues/1360)) ([9456580](https://github.com/patchloom/patchloom/commit/94565807cc0985356dd672056a78ad8ded5187fb))
* doc key alias + ast rename usage hint from runtime scenarios ([#1420](https://github.com/patchloom/patchloom/issues/1420)) ([cfd6057](https://github.com/patchloom/patchloom/commit/cfd6057e1dfd1afeddce4a2ad3d3b136f01d92cc))
* drop indent spaces from feature-gated MCP instruction lines ([#1399](https://github.com/patchloom/patchloom/issues/1399)) ([e946a80](https://github.com/patchloom/patchloom/commit/e946a808df6a85750c12841749fc99049c5bddef))
* emit stderr for no-match errors in text mode and add test coverage ([#1338](https://github.com/patchloom/patchloom/issues/1338)) ([ecfc12a](https://github.com/patchloom/patchloom/commit/ecfc12a4ca318f1bfcc492130baaec6b4b18a208))
* emit stderr for silent no-match errors in doc and undo commands ([#1340](https://github.com/patchloom/patchloom/issues/1340), [#1341](https://github.com/patchloom/patchloom/issues/1341)) ([#1343](https://github.com/patchloom/patchloom/issues/1343)) ([694eb71](https://github.com/patchloom/patchloom/commit/694eb71758162c0645fa186976972488aa5e7eff))
* emit stderr for silent no-match/ambiguous errors in replace and search commands ([#1344](https://github.com/patchloom/patchloom/issues/1344)) ([387acfa](https://github.com/patchloom/patchloom/commit/387acfa0bfac2aff5eb3e50b7eb41e9d889ba137))
* enforce --contain on CLI reads as well as writes ([#1417](https://github.com/patchloom/patchloom/issues/1417)) ([93a64a7](https://github.com/patchloom/patchloom/commit/93a64a7381fe7daf38e857bc8dd524fe7bc45cfa))
* enforce --contain on CLI tx plans ([#1412](https://github.com/patchloom/patchloom/issues/1412)) ([40aad6a](https://github.com/patchloom/patchloom/commit/40aad6a5a3d1b62b2785da1f9b18b4a2111a0898))
* expose schema --tier as clap ValueEnum ([#1427](https://github.com/patchloom/patchloom/issues/1427)) ([ecadbe1](https://github.com/patchloom/patchloom/commit/ecadbe18e256e86a468d58dd5fea1eb6ae2897d6))
* fail --contain replace before scanning escaped paths ([#1415](https://github.com/patchloom/patchloom/issues/1415)) ([b4d3c55](https://github.com/patchloom/patchloom/commit/b4d3c557326ef84160a6cba67b2c7420d62be3e0))
* fallback replace path ignores context/fuzzy + Unicode tests ([#1316](https://github.com/patchloom/patchloom/issues/1316)) ([f757ed2](https://github.com/patchloom/patchloom/commit/f757ed227b5e3aaa75ffdff5f72aaf1f62d99fb4))
* feature-gate custom MCP inventory to match list_tools ([#1395](https://github.com/patchloom/patchloom/issues/1395)) ([c7ea986](https://github.com/patchloom/patchloom/commit/c7ea986629ce13340474354f04d00d7fdcc8401c))
* feature-gate verify HashMap and VerifyResult for non-ast builds ([#1398](https://github.com/patchloom/patchloom/issues/1398)) ([9b312c6](https://github.com/patchloom/patchloom/commit/9b312c67e8d928c2643d1e79d7533b076b1d775a))
* honor --contain for --files-from path lists ([#1418](https://github.com/patchloom/patchloom/issues/1418)) ([d029776](https://github.com/patchloom/patchloom/commit/d029776e1235e9312accead653b931be25a29b99))
* JSON output for no-match cases across doc, search, and md commands ([#1319](https://github.com/patchloom/patchloom/issues/1319)) ([279c2a3](https://github.com/patchloom/patchloom/commit/279c2a392249c76e2bad9aa00b1bee4e7920be81))
* MCP key alias for doc params; lock ast rename order hint ([#1421](https://github.com/patchloom/patchloom/issues/1421)) ([5f0e8b3](https://github.com/patchloom/patchloom/commit/5f0e8b3fd2f54908bf0205c4fb90b674c72a85dd))
* migrate redundant json flag checks to emit_json() return value ([#1326](https://github.com/patchloom/patchloom/issues/1326)) ([2cfc157](https://github.com/patchloom/patchloom/commit/2cfc15732feb0b9064d421f911b6ea0cc4b8c935)), closes [#1324](https://github.com/patchloom/patchloom/issues/1324)
* MPI rotation - exit codes, JSON output, backup perms, editorconfig, docs ([#1354](https://github.com/patchloom/patchloom/issues/1354)) ([49b3188](https://github.com/patchloom/patchloom/commit/49b31888a446b8a75489da55a99b1ba636a24ca5))
* name workspace root in --contain escape errors ([#1414](https://github.com/patchloom/patchloom/issues/1414)) ([a862a54](https://github.com/patchloom/patchloom/commit/a862a542ba23ef073ddfc2c7121805a99d805504))
* patch apply now respects --json/--jsonl flags ([#1318](https://github.com/patchloom/patchloom/issues/1318)) ([5b615f3](https://github.com/patchloom/patchloom/commit/5b615f3611b572665fe7cc95381e283b58fd653d))
* pin release installers and doc write JSON mutation summary ([#1437](https://github.com/patchloom/patchloom/issues/1437)) ([90b91e0](https://github.com/patchloom/patchloom/commit/90b91e06bab28826b5a9195c26ce69e19628b254)), closes [#1433](https://github.com/patchloom/patchloom/issues/1433) [#1434](https://github.com/patchloom/patchloom/issues/1434) [#1436](https://github.com/patchloom/patchloom/issues/1436)
* preserve inline table format during doc set operations ([#1328](https://github.com/patchloom/patchloom/issues/1328)) ([404c9b4](https://github.com/patchloom/patchloom/commit/404c9b4655f963c9b10f71b1ce34e0e85f8c47ae))
* replace string-based error classification with typed NoMatchError ([#1334](https://github.com/patchloom/patchloom/issues/1334)) ([004e78e](https://github.com/patchloom/patchloom/commit/004e78e4c670db63b3bf038a54a535aa91faf391)), closes [#1331](https://github.com/patchloom/patchloom/issues/1331) [#1332](https://github.com/patchloom/patchloom/issues/1332) [#1333](https://github.com/patchloom/patchloom/issues/1333)
* resolve batch and patch input paths under --cwd ([#1444](https://github.com/patchloom/patchloom/issues/1444)) ([9be6776](https://github.com/patchloom/patchloom/commit/9be6776e9a5f93650f2b05bb5e1116a3eb4df157))
* resolve bugs [#1349](https://github.com/patchloom/patchloom/issues/1349) and [#1350](https://github.com/patchloom/patchloom/issues/1350) (exit code and .patchloom exclusion) ([#1352](https://github.com/patchloom/patchloom/issues/1352)) ([a9d63fc](https://github.com/patchloom/patchloom/commit/a9d63fc68a2e55fa3a39e260d25f6823a819d0a9))
* return CHANGES_DETECTED exit code in default preview mode ([#1345](https://github.com/patchloom/patchloom/issues/1345)) ([519401c](https://github.com/patchloom/patchloom/commit/519401c24574199c01f2fc8c030ed6bc177cbd43))
* return CHANGES_DETECTED in default mode for tx, batch, and patch commands ([#1346](https://github.com/patchloom/patchloom/issues/1346)) ([d5693b3](https://github.com/patchloom/patchloom/commit/d5693b311929a6abe374025092fdd932c970e47a))
* split WritePolicyOverride into config vs plan types ([#1356](https://github.com/patchloom/patchloom/issues/1356)) ([aaff244](https://github.com/patchloom/patchloom/commit/aaff2441016337e9f14a302f826431e51b25b832))
* tidy fix defaults match tidy check issues ([#1424](https://github.com/patchloom/patchloom/issues/1424)) ([1f2d2a9](https://github.com/patchloom/patchloom/commit/1f2d2a95adea35c3a1c7b05de9d236418f035fc3))
* undo --json emits structured output on apply success and no-sessions ([#1320](https://github.com/patchloom/patchloom/issues/1320)) ([ae6c4f4](https://github.com/patchloom/patchloom/commit/ae6c4f4a083002b6b95f34ebe801a0b299f98c42))
* use numeric version in agent-rules tx plan example ([#1329](https://github.com/patchloom/patchloom/issues/1329)) ([0e13065](https://github.com/patchloom/patchloom/commit/0e1306568caa949973e9b309c87738aac5bbf771))
* use old/new consistently for ast rename across surfaces ([#1426](https://github.com/patchloom/patchloom/issues/1426)) ([35b5268](https://github.com/patchloom/patchloom/commit/35b5268f389c2b971c293ffa8fc33c36dc63944d))
* wire context anchoring through replace_in_content fuzzy fallback ([#1312](https://github.com/patchloom/patchloom/issues/1312)) ([5a9a7e5](https://github.com/patchloom/patchloom/commit/5a9a7e5c664a843f368c5b66fe0f28138eb490f5))
* write_dispatch preview mode returns exit 0 instead of exit 2 ([#1348](https://github.com/patchloom/patchloom/issues/1348)) ([f419929](https://github.com/patchloom/patchloom/commit/f41992993e4a5d2eda49ac8305f150f53a16bf9f))

## [0.9.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.8.0...patchloom-v0.9.0) (2026-07-01)


### Features

* add --before-context/--after-context to CLI replace and new prepend command ([#1290](https://github.com/patchloom/patchloom/issues/1290)) ([8a576dd](https://github.com/patchloom/patchloom/commit/8a576dd55d106de02b6dd2bd6152d7f9f38f125b))
* add fuzzy fallback to replace_in_content ([#1286](https://github.com/patchloom/patchloom/issues/1286)) ([#1292](https://github.com/patchloom/patchloom/issues/1292)) ([a7c009e](https://github.com/patchloom/patchloom/commit/a7c009e4dbbdecabc6ec813269100d3dc86ba2d2))
* implement agent-host issues [#1287](https://github.com/patchloom/patchloom/issues/1287), [#1288](https://github.com/patchloom/patchloom/issues/1288), [#1289](https://github.com/patchloom/patchloom/issues/1289) ([#1291](https://github.com/patchloom/patchloom/issues/1291)) ([d24dd45](https://github.com/patchloom/patchloom/commit/d24dd45b1b6a08667acd998d30628a4171e77bdc))


### Bug Fixes

* md replace-section preserves blank line before next heading ([#1307](https://github.com/patchloom/patchloom/issues/1307)) ([2ff0f3b](https://github.com/patchloom/patchloom/commit/2ff0f3b5ae79e6c861de1474c516667eee196266))
* md replace-section strips duplicate heading from replacement content ([#1306](https://github.com/patchloom/patchloom/issues/1306)) ([ad9c7d2](https://github.com/patchloom/patchloom/commit/ad9c7d260389c8eac745b9e7c8ff7355a1933383))
* patch check creation, doc move descendant guard, replace exit codes ([#1297](https://github.com/patchloom/patchloom/issues/1297)) ([1760381](https://github.com/patchloom/patchloom/commit/17603818a5dc9e60fd9a4722b801d09555d955d4))
* path traversal bypass in containment and bare unwrap cleanup ([#1296](https://github.com/patchloom/patchloom/issues/1296)) ([19015f9](https://github.com/patchloom/patchloom/commit/19015f94364b500c1f5623f013910eb8b777ad8c))
* preserve YAML quote styles on doc set scalar updates ([#1283](https://github.com/patchloom/patchloom/issues/1283)) ([18f7482](https://github.com/patchloom/patchloom/commit/18f7482708ade50097f699d7d788b5b507892080))
* wire by_extension formatters from .patchloom.toml to run_format_command ([#1285](https://github.com/patchloom/patchloom/issues/1285)) ([b29b78b](https://github.com/patchloom/patchloom/commit/b29b78b0d9a425ce09f2c8486308770173285554))

## [0.8.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.7.0...patchloom-v0.8.0) (2026-07-01)


### Features

* **api:** add text_diff API and unique mode + match_count for replace ([#1269](https://github.com/patchloom/patchloom/issues/1269)) ([519f674](https://github.com/patchloom/patchloom/commit/519f6745619ba3c2fda7d4e168b911a2c45886af)), closes [#1264](https://github.com/patchloom/patchloom/issues/1264) [#1265](https://github.com/patchloom/patchloom/issues/1265)
* **ast:** multi-language rewrite_function_signature ([#1271](https://github.com/patchloom/patchloom/issues/1271)) ([9c179de](https://github.com/patchloom/patchloom/commit/9c179de3a0e9828f3132df1606cfd6210aecdfd5))
* **mcp:** add tool category guide to server instructions ([#1275](https://github.com/patchloom/patchloom/issues/1275)) ([46a8f7e](https://github.com/patchloom/patchloom/commit/46a8f7e62530dd69f21a93d4c857ad9494b52fab)), closes [#1273](https://github.com/patchloom/patchloom/issues/1273)
* **mcp:** improve path descriptions, add server_info, parse_unified_diff API, and fix no-match error signaling ([#1272](https://github.com/patchloom/patchloom/issues/1272)) ([6d77785](https://github.com/patchloom/patchloom/commit/6d77785cd9bd0d191de55e38ec7ffadc5cd287d7))


### Bug Fixes

* address 3 real AI code quality findings ([#1278](https://github.com/patchloom/patchloom/issues/1278)) ([9cb81cf](https://github.com/patchloom/patchloom/commit/9cb81cf41e30cd3f09c53657d5e8ee2aa22597cf))
* skip permission-based tests when running as root ([#1277](https://github.com/patchloom/patchloom/issues/1277)) ([d45671e](https://github.com/patchloom/patchloom/commit/d45671e85801ea6d7f7a5b9e3b78b1101c2420f1))
* update stale counts and add missing MCP integration tests ([#1262](https://github.com/patchloom/patchloom/issues/1262)) ([6cd9e22](https://github.com/patchloom/patchloom/commit/6cd9e229f26c9d682214a9f4229c1c415b310a8b))

## [0.7.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.6.0...patchloom-v0.7.0) (2026-06-30)


### ⚠ BREAKING CHANGES

* rename from/to to old/new in Replace and AstReplace, rename selector to key in doc operations, replace mode: Option<String> with regex: bool in plan Replace, change Plan.version from String to u32 with default 1, support open-ended line ranges ("8:" means line 8 to end).

### Features

* add Windows ARM64 and Linux musl release targets ([#947](https://github.com/patchloom/patchloom/issues/947)) ([8a16a5f](https://github.com/patchloom/patchloom/commit/8a16a5f7d5c3ff4892fc81176e8714060a1f53a4))
* align API field names with LLM priors ([#1214](https://github.com/patchloom/patchloom/issues/1214)) ([026978f](https://github.com/patchloom/patchloom/commit/026978faf05d3186e07da5d0f730bbf921418f2d))
* **ast:** add ast.insert, ast.wrap, ast.imports operations ([#1015](https://github.com/patchloom/patchloom/issues/1015), [#1017](https://github.com/patchloom/patchloom/issues/1017), [#1020](https://github.com/patchloom/patchloom/issues/1020)) ([#1039](https://github.com/patchloom/patchloom/issues/1039)) ([679b985](https://github.com/patchloom/patchloom/commit/679b98519aff16650bc85eaae571dee6b4192473)), closes [#1037](https://github.com/patchloom/patchloom/issues/1037)
* **ast:** Phase C operations and for_each glob batch ([#1040](https://github.com/patchloom/patchloom/issues/1040)) ([d0e0141](https://github.com/patchloom/patchloom/commit/d0e014123779ff47a320e34e04477af54b01fcfa))
* library API parity (FilePrepend, replace_in_content, SearchOptions) ([#1047](https://github.com/patchloom/patchloom/issues/1047)) ([973ae60](https://github.com/patchloom/patchloom/commit/973ae60850a0809893f8e6e2a70e158224f8d32e))
* post-write formatter hook with per-extension config ([#1035](https://github.com/patchloom/patchloom/issues/1035)) ([7fdc38b](https://github.com/patchloom/patchloom/commit/7fdc38bef1dbeb0238b135ede6e7bc1e63c2dd6b))
* pre/post-operation symbol verification for tx plans ([#1036](https://github.com/patchloom/patchloom/issues/1036)) ([edae25a](https://github.com/patchloom/patchloom/commit/edae25a0606d617586371f332bc0efaf76cd793e)), closes [#1019](https://github.com/patchloom/patchloom/issues/1019)
* **tidy:** add --dedent and --indent flags to tidy fix ([#1034](https://github.com/patchloom/patchloom/issues/1034)) ([2e3c9ae](https://github.com/patchloom/patchloom/commit/2e3c9ae7fca243c1aac5b11597054f8ecba1d8b4)), closes [#1021](https://github.com/patchloom/patchloom/issues/1021)
* traverse template interpolations in AST rename and refs ([#1090](https://github.com/patchloom/patchloom/issues/1090)) ([affaed9](https://github.com/patchloom/patchloom/commit/affaed9d92f746728ebd46a19be34bd5b3070dc8))


### Bug Fixes

* --exclude patterns now match relative directory paths ([#1200](https://github.com/patchloom/patchloom/issues/1200)) ([c1cf9c0](https://github.com/patchloom/patchloom/commit/c1cf9c071b29586fbcc9acf597380f77e5ac2853))
* 2 bugs found by code audit round 10 with regression tests ([#1075](https://github.com/patchloom/patchloom/issues/1075)) ([ec95536](https://github.com/patchloom/patchloom/commit/ec95536e81fd6d717754ecfa5905c91a629372af))
* 3 bugs found by code audit round 5 with regression tests ([#1070](https://github.com/patchloom/patchloom/issues/1070)) ([b2886f4](https://github.com/patchloom/patchloom/commit/b2886f48f627e007a12b4c85a9ac9ed4f06f37a4))
* 3 bugs found by code audit round 7 with regression tests ([#1072](https://github.com/patchloom/patchloom/issues/1072)) ([a9ae2f5](https://github.com/patchloom/patchloom/commit/a9ae2f5e8ddaeafc439924b471ec9c624ce42119))
* 4 bugs found by code audit round 11 with regression tests ([#1076](https://github.com/patchloom/patchloom/issues/1076)) ([7a9bdaf](https://github.com/patchloom/patchloom/commit/7a9bdafec0c278ce38d1c7434eb6464d53a006f2))
* 4 bugs found by code audit round 12 with regression tests ([#1077](https://github.com/patchloom/patchloom/issues/1077)) ([ac245e0](https://github.com/patchloom/patchloom/commit/ac245e09f16fe8c3cc37eb3633ebe784086acdb5))
* 4 bugs found by code audit round 3 with regression tests ([#1068](https://github.com/patchloom/patchloom/issues/1068)) ([fe584cd](https://github.com/patchloom/patchloom/commit/fe584cd3ca2ab8cb25ab2ce3491d4f569e3eaa82))
* 4 bugs found by code audit round 9 with regression tests ([#1074](https://github.com/patchloom/patchloom/issues/1074)) ([7ec9bf9](https://github.com/patchloom/patchloom/commit/7ec9bf9f4364d98696d39860f9ea28bca8362df3))
* 5 bugs found by code audit round 2 with regression tests ([#1067](https://github.com/patchloom/patchloom/issues/1067)) ([30390ad](https://github.com/patchloom/patchloom/commit/30390ad5171f2a8e186bffdba98660ddcf44ecc4))
* 5 bugs found by code audit round 4 with regression tests ([#1069](https://github.com/patchloom/patchloom/issues/1069)) ([86f08cc](https://github.com/patchloom/patchloom/commit/86f08cc4c39daed14d0d54d97beaac2a7e50153a))
* 5 bugs found by code audit round 6 with regression tests ([#1071](https://github.com/patchloom/patchloom/issues/1071)) ([bf1aeb7](https://github.com/patchloom/patchloom/commit/bf1aeb7d11a7d0ec3a6f6f64255eeb7946a157ca))
* 5 bugs found by code audit round 8 with regression tests ([#1073](https://github.com/patchloom/patchloom/issues/1073)) ([1b92522](https://github.com/patchloom/patchloom/commit/1b92522cb187569f1922b6aa427a3b153f9f921f))
* 5 bugs found by code audit with regression tests ([#1066](https://github.com/patchloom/patchloom/issues/1066)) ([5132560](https://github.com/patchloom/patchloom/commit/513256083ada30935526b016df49473054036dc2)), closes [#1067](https://github.com/patchloom/patchloom/issues/1067) [#1068](https://github.com/patchloom/patchloom/issues/1068) [#1069](https://github.com/patchloom/patchloom/issues/1069) [#1070](https://github.com/patchloom/patchloom/issues/1070)
* 5 bugs found by LLM audit round 4 ([#1156](https://github.com/patchloom/patchloom/issues/1156)) ([d4e9b1d](https://github.com/patchloom/patchloom/commit/d4e9b1d834798415d8ab7a74a1d57f604e3dedee)), closes [#1151](https://github.com/patchloom/patchloom/issues/1151) [#1152](https://github.com/patchloom/patchloom/issues/1152) [#1153](https://github.com/patchloom/patchloom/issues/1153) [#1154](https://github.com/patchloom/patchloom/issues/1154) [#1155](https://github.com/patchloom/patchloom/issues/1155)
* 5 bugs found by LLM audit round 5 ([#1162](https://github.com/patchloom/patchloom/issues/1162)) ([ca72b4b](https://github.com/patchloom/patchloom/commit/ca72b4b9bcdccd6c9633538b05fe45d79d296396)), closes [#1157](https://github.com/patchloom/patchloom/issues/1157) [#1158](https://github.com/patchloom/patchloom/issues/1158) [#1159](https://github.com/patchloom/patchloom/issues/1159) [#1160](https://github.com/patchloom/patchloom/issues/1160) [#1161](https://github.com/patchloom/patchloom/issues/1161)
* 5 bugs from LLM audit round 10 ([#1192](https://github.com/patchloom/patchloom/issues/1192)) ([045538b](https://github.com/patchloom/patchloom/commit/045538b71ebdae184801e324e57a645223760721)), closes [#1187](https://github.com/patchloom/patchloom/issues/1187) [#1188](https://github.com/patchloom/patchloom/issues/1188) [#1189](https://github.com/patchloom/patchloom/issues/1189) [#1190](https://github.com/patchloom/patchloom/issues/1190) [#1191](https://github.com/patchloom/patchloom/issues/1191)
* 5 bugs from LLM audit round 10 ([#1193](https://github.com/patchloom/patchloom/issues/1193)) ([5c47abf](https://github.com/patchloom/patchloom/commit/5c47abfde715a14fafca06801bb3f27b3ee5e378)), closes [#1187](https://github.com/patchloom/patchloom/issues/1187) [#1188](https://github.com/patchloom/patchloom/issues/1188) [#1189](https://github.com/patchloom/patchloom/issues/1189) [#1190](https://github.com/patchloom/patchloom/issues/1190) [#1191](https://github.com/patchloom/patchloom/issues/1191)
* 5 bugs from LLM audit round 6 ([#1168](https://github.com/patchloom/patchloom/issues/1168)) ([4cf275b](https://github.com/patchloom/patchloom/commit/4cf275baf5796fea8d03adfb8ee15a2a5f2c9203)), closes [#1163](https://github.com/patchloom/patchloom/issues/1163) [#1164](https://github.com/patchloom/patchloom/issues/1164) [#1165](https://github.com/patchloom/patchloom/issues/1165) [#1166](https://github.com/patchloom/patchloom/issues/1166) [#1167](https://github.com/patchloom/patchloom/issues/1167)
* 5 bugs from LLM audit round 7 ([#1174](https://github.com/patchloom/patchloom/issues/1174)) ([e4acc6e](https://github.com/patchloom/patchloom/commit/e4acc6ec6fede67639ecbb29b05b2a2b4d1327ad)), closes [#1169](https://github.com/patchloom/patchloom/issues/1169) [#1170](https://github.com/patchloom/patchloom/issues/1170) [#1171](https://github.com/patchloom/patchloom/issues/1171) [#1172](https://github.com/patchloom/patchloom/issues/1172) [#1173](https://github.com/patchloom/patchloom/issues/1173)
* 5 bugs from LLM audit round 8 ([#1180](https://github.com/patchloom/patchloom/issues/1180)) ([e841252](https://github.com/patchloom/patchloom/commit/e8412528691acab8318164b916a07de4dd3f82b1)), closes [#1175](https://github.com/patchloom/patchloom/issues/1175) [#1176](https://github.com/patchloom/patchloom/issues/1176) [#1177](https://github.com/patchloom/patchloom/issues/1177) [#1178](https://github.com/patchloom/patchloom/issues/1178) [#1179](https://github.com/patchloom/patchloom/issues/1179)
* 5 bugs from LLM audit round 9 ([#1186](https://github.com/patchloom/patchloom/issues/1186)) ([b6fe1bf](https://github.com/patchloom/patchloom/commit/b6fe1bf841515acba3de8592960a47e09dad63a2)), closes [#1181](https://github.com/patchloom/patchloom/issues/1181) [#1182](https://github.com/patchloom/patchloom/issues/1182) [#1183](https://github.com/patchloom/patchloom/issues/1183) [#1184](https://github.com/patchloom/patchloom/issues/1184) [#1185](https://github.com/patchloom/patchloom/issues/1185)
* 5 LLM-audit round 2 bugs across AST, MCP, and plan engine ([#1144](https://github.com/patchloom/patchloom/issues/1144)) ([6bce5b8](https://github.com/patchloom/patchloom/commit/6bce5b8683e8ca8d3f520f64f8ca93f6c9fedb76)), closes [#1139](https://github.com/patchloom/patchloom/issues/1139) [#1140](https://github.com/patchloom/patchloom/issues/1140) [#1141](https://github.com/patchloom/patchloom/issues/1141) [#1142](https://github.com/patchloom/patchloom/issues/1142) [#1143](https://github.com/patchloom/patchloom/issues/1143)
* 5 LLM-audit round 3 bugs across write, config, rename, schema, verify ([#1150](https://github.com/patchloom/patchloom/issues/1150)) ([e8e7315](https://github.com/patchloom/patchloom/commit/e8e7315fe961b195a153460c038b4ed76fb2373b)), closes [#1145](https://github.com/patchloom/patchloom/issues/1145) [#1146](https://github.com/patchloom/patchloom/issues/1146) [#1147](https://github.com/patchloom/patchloom/issues/1147) [#1148](https://github.com/patchloom/patchloom/issues/1148) [#1149](https://github.com/patchloom/patchloom/issues/1149)
* 9 bugs found by code review with regression tests ([#1064](https://github.com/patchloom/patchloom/issues/1064)) ([b78329b](https://github.com/patchloom/patchloom/commit/b78329b6435ef844f8fdb7fa9200fe2d07d77bb5))
* 9 LLM-audit bugs with tests across imports, markdown, tx, and CLI ([#1138](https://github.com/patchloom/patchloom/issues/1138)) ([8c41ba6](https://github.com/patchloom/patchloom/commit/8c41ba6bf96961dfe5c117db67565f316c650005)), closes [#1129](https://github.com/patchloom/patchloom/issues/1129) [#1130](https://github.com/patchloom/patchloom/issues/1130) [#1131](https://github.com/patchloom/patchloom/issues/1131) [#1132](https://github.com/patchloom/patchloom/issues/1132) [#1133](https://github.com/patchloom/patchloom/issues/1133) [#1134](https://github.com/patchloom/patchloom/issues/1134) [#1135](https://github.com/patchloom/patchloom/issues/1135) [#1136](https://github.com/patchloom/patchloom/issues/1136) [#1137](https://github.com/patchloom/patchloom/issues/1137)
* add dedicated Ruby AST symbol extractor ([#1241](https://github.com/patchloom/patchloom/issues/1241)) ([5017bad](https://github.com/patchloom/patchloom/commit/5017badb1d9d0c11878fbbaffcb0c79e6b3e79a4))
* add verbose diagnostic coverage across all commands ([#1118](https://github.com/patchloom/patchloom/issues/1118)) ([62332cf](https://github.com/patchloom/patchloom/commit/62332cf4f3249c9e34a06ad9f0f6715d06c96859)), closes [#1117](https://github.com/patchloom/patchloom/issues/1117)
* address AI code quality findings across 4 files ([#1218](https://github.com/patchloom/patchloom/issues/1218)) ([93f0af7](https://github.com/patchloom/patchloom/commit/93f0af739ef5cdd52405a3ba2a156db6e8f38ba0))
* address issues [#1101](https://github.com/patchloom/patchloom/issues/1101), [#1107](https://github.com/patchloom/patchloom/issues/1107), [#1108](https://github.com/patchloom/patchloom/issues/1108), [#1111](https://github.com/patchloom/patchloom/issues/1111) (items 2, 3, 6) ([#1113](https://github.com/patchloom/patchloom/issues/1113)) ([4580802](https://github.com/patchloom/patchloom/commit/45808029826e02f86abd9f8f539a02a23a746c90))
* assert_count ok field, add_imports placement, explain display, batch grammar ([#1094](https://github.com/patchloom/patchloom/issues/1094)) ([bdf6be0](https://github.com/patchloom/patchloom/commit/bdf6be06a47b625942054d50b977e1fd2f2a1a94))
* ast groups Go receiver methods under their receiver type ([#1206](https://github.com/patchloom/patchloom/issues/1206)) ([f4e33cf](https://github.com/patchloom/patchloom/commit/f4e33cffae1d316b2a3ffc08a6d17e64c06c6eaf))
* ast read qualified name tries all matching parents ([#1205](https://github.com/patchloom/patchloom/issues/1205)) ([81036ea](https://github.com/patchloom/patchloom/commit/81036eac58bd3772dfe61c002479559d15babc4e))
* ast search pattern mode silently fails on meta-variables ([#1240](https://github.com/patchloom/patchloom/issues/1240)) ([3709a2a](https://github.com/patchloom/patchloom/commit/3709a2a4bc901cb10c1902bb4c2fdcf8001a47fb))
* ATX heading CommonMark compliance and reorder slice panic ([#1084](https://github.com/patchloom/patchloom/issues/1084)) ([c2077a8](https://github.com/patchloom/patchloom/commit/c2077a818b3f20339cdc106929c5c7f68b524ab9))
* C++ qualified name handling in AST operations and refactor traversal ([#1055](https://github.com/patchloom/patchloom/issues/1055)) ([bddf621](https://github.com/patchloom/patchloom/commit/bddf62151ce9eecbc13d5e71d692315fd9d3055d))
* C++ qualified name lookup and empty append spurious newline ([#1054](https://github.com/patchloom/patchloom/issues/1054)) ([dd45ec8](https://github.com/patchloom/patchloom/commit/dd45ec8736bf28da70a67a2f3ddd324d50b3d032)), closes [#1052](https://github.com/patchloom/patchloom/issues/1052) [#1053](https://github.com/patchloom/patchloom/issues/1053)
* clean trailing whitespace from YAML CST after key deletion ([#1237](https://github.com/patchloom/patchloom/issues/1237)) ([4311554](https://github.com/patchloom/patchloom/commit/43115546f7f71e8d859f000a9b60145227de50c0))
* close verbose coverage gaps in read, doc, explain, init, schema ([#1120](https://github.com/patchloom/patchloom/issues/1120)) ([9cc8b22](https://github.com/patchloom/patchloom/commit/9cc8b229a4bf78d98552e57ebd03c573c8a91e11)), closes [#1119](https://github.com/patchloom/patchloom/issues/1119)
* config color=auto spurious warning, ast search global max-results ([#1093](https://github.com/patchloom/patchloom/issues/1093)) ([2c7c976](https://github.com/patchloom/patchloom/commit/2c7c9761b26f8d702fd8e5226389192155b82404))
* context-filtered replace, multi-doc YAML, nested predicates, simple-array delete-where ([#1248](https://github.com/patchloom/patchloom/issues/1248)) ([1dfc4ea](https://github.com/patchloom/patchloom/commit/1dfc4ea14283c4e72e9715f9ef10ca6e8ac868d3)), closes [#1244](https://github.com/patchloom/patchloom/issues/1244) [#1245](https://github.com/patchloom/patchloom/issues/1245) [#1246](https://github.com/patchloom/patchloom/issues/1246) [#1247](https://github.com/patchloom/patchloom/issues/1247)
* convention violations and stale doc comments from [#1208](https://github.com/patchloom/patchloom/issues/1208) rename ([#1219](https://github.com/patchloom/patchloom/issues/1219)) ([d8f9613](https://github.com/patchloom/patchloom/commit/d8f96138e66b3b8ea28d3467ab579feb6ece65c0))
* create with empty content now actually creates the file ([#1233](https://github.com/patchloom/patchloom/issues/1233)) ([4501590](https://github.com/patchloom/patchloom/commit/4501590f46d2b3ae137871d32ce37a404dccd02b))
* dead code and weak test assertions ([#1058](https://github.com/patchloom/patchloom/issues/1058)) ([d1e19c5](https://github.com/patchloom/patchloom/commit/d1e19c594217cd69fe75f2b0fcbc51c9987227db))
* doc operations no longer reformat unchanged JSON files ([#1204](https://github.com/patchloom/patchloom/issues/1204)) ([3f1c478](https://github.com/patchloom/patchloom/commit/3f1c478d3ba01fa0c4b2086179abc2e2a149a342))
* enable multi_line(true) on all regex builders for consistent anchor behavior ([#1254](https://github.com/patchloom/patchloom/issues/1254)) ([fe0868a](https://github.com/patchloom/patchloom/commit/fe0868afc4f955cfd8838672d5934f2a4e63aa4a))
* ensure_final_newline respects EOL mode ([#994](https://github.com/patchloom/patchloom/issues/994)) ([#995](https://github.com/patchloom/patchloom/issues/995)) ([5a9cdbc](https://github.com/patchloom/patchloom/commit/5a9cdbcc767b38a691f16acf89652a63e7d3eb75))
* extract C/C++ pointer-returning functions in AST listing ([#1242](https://github.com/patchloom/patchloom/issues/1242)) ([93bf306](https://github.com/patchloom/patchloom/commit/93bf30638d3c8ede645239110082c5a03532e94a))
* for_each escape mechanism, AST span overlap detection ([#1114](https://github.com/patchloom/patchloom/issues/1114)) ([f72fb60](https://github.com/patchloom/patchloom/commit/f72fb6076bc6d579f859c6e7d8967dd79f4bc62a))
* four bugs in refs, selector parser, fallback, and backup ([#1081](https://github.com/patchloom/patchloom/issues/1081)) ([5ba43b3](https://github.com/patchloom/patchloom/commit/5ba43b3223f5dbe7e0cc1e0194260d4f465997bd))
* handle CR and CRLF line endings in replace_whole_lines ([#1000](https://github.com/patchloom/patchloom/issues/1000)) ([098c1bf](https://github.com/patchloom/patchloom/commit/098c1bfd9bd39c7ed9e13c72317ccb2b93287e27)), closes [#999](https://github.com/patchloom/patchloom/issues/999)
* handle CR-only line endings in collapse_blanks and trim_trailing_whitespace ([#998](https://github.com/patchloom/patchloom/issues/998)) ([2c43864](https://github.com/patchloom/patchloom/commit/2c43864b35398b736cf188f9141a776d35cc0dd7)), closes [#996](https://github.com/patchloom/patchloom/issues/996)
* hunk context anchors, patch CRLF preservation, TOML null warning ([#1087](https://github.com/patchloom/patchloom/issues/1087)) ([31c5f94](https://github.com/patchloom/patchloom/commit/31c5f94b5070d5d881a745d767051aac5b0fe0df))
* impl trait naming, deletion patch path, Go grouped types ([#1085](https://github.com/patchloom/patchloom/issues/1085)) ([804aa09](https://github.com/patchloom/patchloom/commit/804aa090f04953458f5cdb73237bdf76ed01a270))
* improve multi-doc YAML detection, multi-line context matching, and test coverage ([#1252](https://github.com/patchloom/patchloom/issues/1252)) ([46f736f](https://github.com/patchloom/patchloom/commit/46f736fac2a72094749e8606f8ab07e4a2362027))
* include `word` node kind in AST rename for shell/bash ([#1243](https://github.com/patchloom/patchloom/issues/1243)) ([c0a8322](https://github.com/patchloom/patchloom/commit/c0a83226696cd0f82f4c74050c87e9f8a3cbae30))
* insert_inside single-line containers, unwrap_module brace-line content, backup restore error propagation ([#1098](https://github.com/patchloom/patchloom/issues/1098)) ([52a7b4b](https://github.com/patchloom/patchloom/commit/52a7b4b475820c7aae0df96a770957ed0773927f))
* Java static import path, Python from-import path, YAML key scope escape ([#1086](https://github.com/patchloom/patchloom/issues/1086)) ([23451e1](https://github.com/patchloom/patchloom/commit/23451e1c402253d851fd6c6454f099d41c425798))
* MCP description key/selector, rename backup order, line range end=0, path validation ([#1226](https://github.com/patchloom/patchloom/issues/1226)) ([eb95641](https://github.com/patchloom/patchloom/commit/eb9564105a440a008b6c67be223532b60a5c910c))
* MCP empty pattern, reverse deps precision, rollback logging, backup warning, Windows shell escape ([#1224](https://github.com/patchloom/patchloom/issues/1224)) ([189621a](https://github.com/patchloom/patchloom/commit/189621a311294c9b9deb2c05cec92928b5216460))
* MCP replace_text false warnings with case_insensitive, add md_dedupe_headings tool ([#1097](https://github.com/patchloom/patchloom/issues/1097)) ([bd24512](https://github.com/patchloom/patchloom/commit/bd2451249919f3d2dc5815f185c299f4ef2061e5))
* md --check JSON now reports actual has_changes value ([#1202](https://github.com/patchloom/patchloom/issues/1202)) ([7ae8854](https://github.com/patchloom/patchloom/commit/7ae885404ad92fd959ca347827e9fea0b215dab9))
* merge-check exit code masked by --allow-conflicts, find_match_global panic ([#1092](https://github.com/patchloom/patchloom/issues/1092)) ([74b9f2c](https://github.com/patchloom/patchloom/commit/74b9f2ca24b803c67c50f855d33da7285e6374da))
* multi-perspective improvement - tests, docs, and error context ([#956](https://github.com/patchloom/patchloom/issues/956)) ([a77afde](https://github.com/patchloom/patchloom/commit/a77afdeb10c012905ea81fe56054809d73ab94f3))
* node_signature destructuring brace, flatten_value dot-key quoting ([#1096](https://github.com/patchloom/patchloom/issues/1096)) ([ba45fd3](https://github.com/patchloom/patchloom/commit/ba45fd3616a5f1ff1041d654ce8b816374d02482))
* patch check reports stale files in human-readable mode, suppress false would-modify ([#1207](https://github.com/patchloom/patchloom/issues/1207)) ([a827511](https://github.com/patchloom/patchloom/commit/a8275117cccca022da090b626a3184f5bf4a7d33))
* patch merge exit code, dedent tabs, confirm double-prompt ([#1089](https://github.com/patchloom/patchloom/issues/1089)) ([9e19306](https://github.com/patchloom/patchloom/commit/9e1930646127abac07e17514a17e0f60e70a6f6e))
* Phase C AST ops improvements from multi-perspective review ([#1046](https://github.com/patchloom/patchloom/issues/1046)) ([465ef09](https://github.com/patchloom/patchloom/commit/465ef092be939e980e6a5fa75147596e6bb5052a))
* preserve YAML quote styles and key order on doc delete ([#1239](https://github.com/patchloom/patchloom/issues/1239)) ([9f3eb70](https://github.com/patchloom/patchloom/commit/9f3eb70def7c43bba6342c51917db86d548f0412))
* remove dead code and misleading #[allow(dead_code)] in tx engine ([#1060](https://github.com/patchloom/patchloom/issues/1060)) ([c675782](https://github.com/patchloom/patchloom/commit/c675782e4a174d0fc7ae4cf8869bd40ecdb6f738)), closes [#1059](https://github.com/patchloom/patchloom/issues/1059)
* replace --if-exists --json, ast refs const, doc move intra-array ([#1197](https://github.com/patchloom/patchloom/issues/1197)) ([dbd97eb](https://github.com/patchloom/patchloom/commit/dbd97eb6e0be247194b129bc7ab6610aee15f4b5))
* replace unreachable!() with bail!() and propagate schema errors ([#1222](https://github.com/patchloom/patchloom/issues/1222)) ([626c2b5](https://github.com/patchloom/patchloom/commit/626c2b510bfb6b4acc0b66f35be09ef19b2e49fe))
* resolve 5 issues (is_file guard, multiline search, prepend newline, split duplicate, find_function_span) ([#1051](https://github.com/patchloom/patchloom/issues/1051)) ([732765b](https://github.com/patchloom/patchloom/commit/732765b76f50befa2bad829bf195dc8152fda9ba))
* resolve symlinks in atomic_write, surface specific table_append errors ([#1232](https://github.com/patchloom/patchloom/issues/1232)) ([7f41306](https://github.com/patchloom/patchloom/commit/7f413063124c3c6b55aee8c8a1ddbfa2c52926ed))
* resolve tech-debt issues [#985](https://github.com/patchloom/patchloom/issues/985)-[#989](https://github.com/patchloom/patchloom/issues/989) ([#990](https://github.com/patchloom/patchloom/issues/990)) ([60630ed](https://github.com/patchloom/patchloom/commit/60630ed7d4ad85a91dffc57d0b0de14d0c115bc1)), closes [#986](https://github.com/patchloom/patchloom/issues/986) [#987](https://github.com/patchloom/patchloom/issues/987) [#988](https://github.com/patchloom/patchloom/issues/988)
* retry TLS connection in HTTPS MCP test to handle startup race ([#1259](https://github.com/patchloom/patchloom/issues/1259)) ([70df28f](https://github.com/patchloom/patchloom/commit/70df28f02ff4e752ca71057bfd1d9a12a1b92f3b)), closes [#1258](https://github.com/patchloom/patchloom/issues/1258)
* sequential undo now advances through backup sessions ([#1201](https://github.com/patchloom/patchloom/issues/1201)) ([465ea80](https://github.com/patchloom/patchloom/commit/465ea807f218794694f473f2afdcb5784ab75b3c))
* setext heading body offset and CRLF bare CR normalization ([#993](https://github.com/patchloom/patchloom/issues/993)) ([478804d](https://github.com/patchloom/patchloom/commit/478804d7387ee3bbf4305802b2c26c521b3900dc)), closes [#991](https://github.com/patchloom/patchloom/issues/991) [#992](https://github.com/patchloom/patchloom/issues/992)
* strengthen weak assertion and replace panic with Result ([#1128](https://github.com/patchloom/patchloom/issues/1128)) ([cf5bdb6](https://github.com/patchloom/patchloom/commit/cf5bdb6db1794367600c741a64eac21bcc04f1d0)), closes [#1126](https://github.com/patchloom/patchloom/issues/1126) [#1127](https://github.com/patchloom/patchloom/issues/1127)
* strict rollback restores collateral files from format steps ([#1116](https://github.com/patchloom/patchloom/issues/1116)) ([5d28c15](https://github.com/patchloom/patchloom/commit/5d28c15a70d2188b2f77933b083a7eb2341377af))
* strip orphaned YAML comments that migrate inline after key deletion ([#1238](https://github.com/patchloom/patchloom/issues/1238)) ([4e1e8ce](https://github.com/patchloom/patchloom/commit/4e1e8ce88d89ed80ccd458295103c799e57a8d3d))
* support file creation and deletion in patch apply ([#1235](https://github.com/patchloom/patchloom/issues/1235)) ([0e92d8c](https://github.com/patchloom/patchloom/commit/0e92d8c086d6bcbd7a86e2aa886a5681531d2210))
* suppress misleading 'modified' message when apply has no changes ([#1234](https://github.com/patchloom/patchloom/issues/1234)) ([9ddd939](https://github.com/patchloom/patchloom/commit/9ddd939d4ce92e2a3d79e9cff044eb8098f414ac))
* systematic CRLF preservation, frontmatter parsing, decorator spans, multi-declarator const, YAML comments, replace count isolation ([#1112](https://github.com/patchloom/patchloom/issues/1112)) ([c95a564](https://github.com/patchloom/patchloom/commit/c95a564e946d87f117750b509767310b3841e0f0))
* table_append error messages and ast map file grouping ([#1229](https://github.com/patchloom/patchloom/issues/1229)) ([1dd6c8e](https://github.com/patchloom/patchloom/commit/1dd6c8e56319aae25f297fa1fa2100900ba7dd84))
* three bugs in insert, config defaults, and status separators ([#1080](https://github.com/patchloom/patchloom/issues/1080)) ([40b901b](https://github.com/patchloom/patchloom/commit/40b901b24c28f49a737cab3271d3bb6fe9f8d1ae))
* three bugs in markdown ops and schema type rendering ([#1082](https://github.com/patchloom/patchloom/issues/1082)) ([c7b75a0](https://github.com/patchloom/patchloom/commit/c7b75a02b3ea72770fa9e76de9d9ce61694b981c))
* three bugs in replace, reorder, and rewrite_function_signature ([#1078](https://github.com/patchloom/patchloom/issues/1078)) ([58210ca](https://github.com/patchloom/patchloom/commit/58210cae623f6c52ba6c0e5a1bf2359925b64e45))
* three bugs in symbol spans, inline code stripping, and line ending handling ([#1079](https://github.com/patchloom/patchloom/issues/1079)) ([e85c1ee](https://github.com/patchloom/patchloom/commit/e85c1ee7e09142865045cdc2bcdd13fb5519f418))
* tidy check --respect-editorconfig now detects EOL mismatches ([#1199](https://github.com/patchloom/patchloom/issues/1199)) ([80a739d](https://github.com/patchloom/patchloom/commit/80a739d3d4434d0da679c4508df0b3d386598f2f))
* tidy check --respect-editorconfig now honors trim_trailing_whitespace ([#1203](https://github.com/patchloom/patchloom/issues/1203)) ([641a035](https://github.com/patchloom/patchloom/commit/641a0353fee335acd9f27e3ed4df810e6693fed5))
* tidy check detects EOL mismatches, md upsert-bullet accepts dash-prefixed values ([#1198](https://github.com/patchloom/patchloom/issues/1198)) ([5028e90](https://github.com/patchloom/patchloom/commit/5028e90ed1744ed1ecee0a941821cc80fbef3be3))
* tighten error matching, explain flags, and MCP doc examples ([#1225](https://github.com/patchloom/patchloom/issues/1225)) ([b797bd7](https://github.com/patchloom/patchloom/commit/b797bd7d748daf518ed053e42549e2810550e01e))
* update stale API field names in bench script and README ([#1217](https://github.com/patchloom/patchloom/issues/1217)) ([cd574f2](https://github.com/patchloom/patchloom/commit/cd574f2aa3f9d294215dfddb852597a1be76c04c)), closes [#1215](https://github.com/patchloom/patchloom/issues/1215) [#1216](https://github.com/patchloom/patchloom/issues/1216)
* upsert_bullet trailing space trim, tidy empty file, git add ./, doc merge conflict ([#1095](https://github.com/patchloom/patchloom/issues/1095)) ([51cc510](https://github.com/patchloom/patchloom/commit/51cc51091a59cb43651d7f958e859ad34559a1fd))
* use correct label for non-required validation step failures ([#1236](https://github.com/patchloom/patchloom/issues/1236)) ([ceef67f](https://github.com/patchloom/patchloom/commit/ceef67f9743d051da38d844175adbb61ac934fb1))
* validate whole-line+insert conflict, MCP context size, multiline attrs ([#1091](https://github.com/patchloom/patchloom/issues/1091)) ([ffc6b3e](https://github.com/patchloom/patchloom/commit/ffc6b3e2cac633fbadc0a51373e0780f80321deb))
* validate_edit nth, atomic_write symlink perms, rollback create-then-delete ([#1065](https://github.com/patchloom/patchloom/issues/1065)) ([e854b7c](https://github.com/patchloom/patchloom/commit/e854b7c5109eb8e5c80d838928e5e941e5d7315f))
* wrap.rs missing full_symbol_span, extract.rs brace detection, imports.rs scope awareness ([#1083](https://github.com/patchloom/patchloom/issues/1083)) ([6cb2dbe](https://github.com/patchloom/patchloom/commit/6cb2dbe0d179cb2be22eb661d799d96c73a30ec9))


### Performance Improvements

* build reverse dep map upfront in ast_impact; fix CONTRIBUTING.md ([#949](https://github.com/patchloom/patchloom/issues/949)) ([9ffd1bb](https://github.com/patchloom/patchloom/commit/9ffd1bb97a282ce423371a94ff792aa2d9a9b55d))


### Reverts

* remove speculative path validation and patch guard ([#1227](https://github.com/patchloom/patchloom/issues/1227)) ([9806567](https://github.com/patchloom/patchloom/commit/9806567b722ea31e94b49278dea1cb2e8c8b9ce7))

## [0.6.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.5.0...patchloom-v0.6.0) (2026-06-25)


### Features

* expose AST via MCP, broaden test coverage, add config/EditorConfig/fuzz improvements ([#924](https://github.com/patchloom/patchloom/issues/924)) ([58ae131](https://github.com/patchloom/patchloom/commit/58ae131a3b092cdbd66e48108d8302a03f0a7ccf))


### Bug Fixes

* add concurrent-write warnings to MCP tool descriptions ([#908](https://github.com/patchloom/patchloom/issues/908)) ([1546eff](https://github.com/patchloom/patchloom/commit/1546eff4278b9824cfa77d08c289be599958f7e0)), closes [#892](https://github.com/patchloom/patchloom/issues/892)
* address 5 structural audit findings ([#887](https://github.com/patchloom/patchloom/issues/887)) ([17e7fd0](https://github.com/patchloom/patchloom/commit/17e7fd01d6e69baaf6a379aa5a8bec44547f1812))
* AST improvements ([#927](https://github.com/patchloom/patchloom/issues/927)-[#931](https://github.com/patchloom/patchloom/issues/931)) ([#932](https://github.com/patchloom/patchloom/issues/932)) ([9b49126](https://github.com/patchloom/patchloom/commit/9b49126e27557ca4ca9c654899897145ce6a1f46)), closes [#928](https://github.com/patchloom/patchloom/issues/928) [#929](https://github.com/patchloom/patchloom/issues/929) [#930](https://github.com/patchloom/patchloom/issues/930)
* AST MCP test coverage, docs, param validation, and git arg guard ([#925](https://github.com/patchloom/patchloom/issues/925)) ([513808b](https://github.com/patchloom/patchloom/commit/513808bd6c57d198e48c36b388ec82e5cfe230b9))
* ast WritePolicy + confirm support, replace JSONL no-match ([#913](https://github.com/patchloom/patchloom/issues/913)) ([1bc2e20](https://github.com/patchloom/patchloom/commit/1bc2e208ae8a373e809fd2f09fe3c356fce1d4e8))
* exit_code_to_result uses fallback for all exit codes; rename stale test ([#941](https://github.com/patchloom/patchloom/issues/941)) ([1e54c90](https://github.com/patchloom/patchloom/commit/1e54c90284c197e95b30b91bcf45e5891ac770e1)), closes [#939](https://github.com/patchloom/patchloom/issues/939) [#940](https://github.com/patchloom/patchloom/issues/940)
* flatten includes empty arrays and empty objects ([#897](https://github.com/patchloom/patchloom/issues/897)) ([be2093a](https://github.com/patchloom/patchloom/commit/be2093a2f178c042d723dfc594a9ebb7eb873c5c)), closes [#894](https://github.com/patchloom/patchloom/issues/894)
* git arg guard, ast_rename no-op guard, 6 new AST MCP tests, ref docs ([#926](https://github.com/patchloom/patchloom/issues/926)) ([cdd9f98](https://github.com/patchloom/patchloom/commit/cdd9f98b638ece648aa089689b3ede30c05ca5c9))
* make release notes cleanup non-fatal (continue-on-error) ([#874](https://github.com/patchloom/patchloom/issues/874)) ([a18d65e](https://github.com/patchloom/patchloom/commit/a18d65e25c833c1339db4bc1e71be380626bdac4))
* preserve idempotent delete semantics in tx engine ([#889](https://github.com/patchloom/patchloom/issues/889)) ([39a5b87](https://github.com/patchloom/patchloom/commit/39a5b875444c0eb9e8c055a8b83bdd0ce17a944c))
* remove release PR body editor that broke v0.5.0 release ([#873](https://github.com/patchloom/patchloom/issues/873)) ([6749e89](https://github.com/patchloom/patchloom/commit/6749e8904fd708afd97d0972f8b7567ba08317e4))
* tx validation gaps, search --jsonl no-match, YAML MCP tests ([#907](https://github.com/patchloom/patchloom/issues/907)) ([327f2a6](https://github.com/patchloom/patchloom/commit/327f2a6fa4b89cdddca4ecf40b9d7a160d9baac4))
* validate delete_where predicates and extract DocMutation dispatch ([#888](https://github.com/patchloom/patchloom/issues/888)) ([b2b5d00](https://github.com/patchloom/patchloom/commit/b2b5d00c05d9a6cf413c89d93ff2574e7d5f4868))


### Performance Improvements

* MCP parallelism, tree cache, spawn_blocking; test: PageRank + unsupported lang ([#938](https://github.com/patchloom/patchloom/issues/938)) ([fa6fa29](https://github.com/patchloom/patchloom/commit/fa6fa293f77a6d612dde34c5a523705047a5ca71))

## [0.5.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.4.0...patchloom-v0.5.0) (2026-06-24)


### Features

* add Streamable HTTP/HTTPS transport to mcp-server ([#866](https://github.com/patchloom/patchloom/issues/866)) ([30124e3](https://github.com/patchloom/patchloom/commit/30124e3ff7ca8120882684f8876b1f8c079fa57b))
* Agent embedder [#805](https://github.com/patchloom/patchloom/issues/805) downstream polish (PlanReport, search/AST docs, versions) ([#810](https://github.com/patchloom/patchloom/issues/810)) ([be7db34](https://github.com/patchloom/patchloom/commit/be7db3413ff02b7c763b005336d5b666d83e422b))
* Library embedder follow-ups ([#811](https://github.com/patchloom/patchloom/issues/811)-[#815](https://github.com/patchloom/patchloom/issues/815)) ([#817](https://github.com/patchloom/patchloom/issues/817)) ([f421f57](https://github.com/patchloom/patchloom/commit/f421f57c95145372b7aed22aea2cc0ef3a7f685b))
* Library embedder follow-ups for execute_plan typed return, search primitives/format/ignore helper, richer types, errors, versions sync ([#811](https://github.com/patchloom/patchloom/issues/811)-[#815](https://github.com/patchloom/patchloom/issues/815)) ([#816](https://github.com/patchloom/patchloom/issues/816)) ([4dcddf4](https://github.com/patchloom/patchloom/commit/4dcddf47e96e91ccae94fe231ecbf5189a2b7539))
* full CLI/MCP/plan parity for agent search ignore layering ([#821](https://github.com/patchloom/patchloom/issues/821)) ([#822](https://github.com/patchloom/patchloom/issues/822)) ([f7c0a8f](https://github.com/patchloom/patchloom/commit/f7c0a8fde8c2f04591ec0c22eb36374380e4f043))
* library embedding gaps for pure 'ast'+'files' ([#792](https://github.com/patchloom/patchloom/issues/792)) ([#793](https://github.com/patchloom/patchloom/issues/793)) ([f0f99ef](https://github.com/patchloom/patchloom/commit/f0f99ef2b137633463312aad4be782868f2fda6e))
* **lib:** ungate files helpers + add directory search API ([#773](https://github.com/patchloom/patchloom/issues/773) [#774](https://github.com/patchloom/patchloom/issues/774)) ([#775](https://github.com/patchloom/patchloom/issues/775)) ([505240c](https://github.com/patchloom/patchloom/commit/505240c6d48894e937ad775863147d12345b890f))
* **mcp:** add execute_plan tool for multi-step tx plans + document cross-call semantics ([#827](https://github.com/patchloom/patchloom/issues/827)) ([#829](https://github.com/patchloom/patchloom/issues/829)) ([9b66e9a](https://github.com/patchloom/patchloom/commit/9b66e9abc5442b3a47001ce1e723268fc34559ba))
* search ignore customization for [#796](https://github.com/patchloom/patchloom/issues/796), AST rewrite helpers for [#797](https://github.com/patchloom/patchloom/issues/797), guard/WritePolicy audit+docs for [#801](https://github.com/patchloom/patchloom/issues/801) ([#809](https://github.com/patchloom/patchloom/issues/809)) ([4ee9bb5](https://github.com/patchloom/patchloom/commit/4ee9bb5ab1442e9c7ea9f96f4eff3e8b05cb460d))


### Bug Fixes

* align version strings to 0.4 and expose search_one_file (embedder feedback on [#817](https://github.com/patchloom/patchloom/issues/817)) ([#818](https://github.com/patchloom/patchloom/issues/818)) ([1637cb3](https://github.com/patchloom/patchloom/commit/1637cb33cdebf06cb3a5af45f495aef5299cd85d))
* **containment:** make allow_temp_directory() and allow_workspace_and_temp_dir() handle conventional /tmp paths on macOS ([#781](https://github.com/patchloom/patchloom/issues/781)) ([#782](https://github.com/patchloom/patchloom/issues/782)) ([15bdc53](https://github.com/patchloom/patchloom/commit/15bdc53c52563f1a0288fb50a6f8ac3c29c8a123))
* FOSSA false positive and TLS error path test ([#870](https://github.com/patchloom/patchloom/issues/870)) ([2c81d04](https://github.com/patchloom/patchloom/commit/2c81d04c6f09d6d478c160cc9ff2a0041f691208))
* HTTPS banner shows real port; add TLS round-trip test ([#869](https://github.com/patchloom/patchloom/issues/869)) ([df6839f](https://github.com/patchloom/patchloom/commit/df6839ffba996a2a3464498c9687d43c6f29a74d)), closes [#867](https://github.com/patchloom/patchloom/issues/867) [#868](https://github.com/patchloom/patchloom/issues/868)
* remove redundant allow(dead_code) and fix vacuous test assertions ([#865](https://github.com/patchloom/patchloom/issues/865)) ([8717eb2](https://github.com/patchloom/patchloom/commit/8717eb220653a8bf3795a309568f5e43c964eef0))
* route file MCP tools through tx engine for structured JSON responses ([#861](https://github.com/patchloom/patchloom/issues/861)) ([cd65cf6](https://github.com/patchloom/patchloom/commit/cd65cf6c14bacaf7bb04624462758901734aaf2a)), closes [#859](https://github.com/patchloom/patchloom/issues/859)
* YAML nested keys structure and md move-section bodies ([#824](https://github.com/patchloom/patchloom/issues/824), [#825](https://github.com/patchloom/patchloom/issues/825)) ([#826](https://github.com/patchloom/patchloom/issues/826)) ([26eb0fc](https://github.com/patchloom/patchloom/commit/26eb0fc33e5b4c82f82bccf8a1cfaa4691f83fad))

## [0.4.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.3.0...patchloom-v0.4.0) (2026-06-22)


### ⚠ BREAKING CHANGES

* All public structs and enums in the API surface are now marked #[non_exhaustive]. External code that constructs these types via struct literals must use ..Default::default() or equivalent patterns. Serde deserialization (the primary construction path) is unaffected.

### Features

* add --confirm flag for interactive preview-then-apply workflow ([c7c0796](https://github.com/patchloom/patchloom/commit/c7c07966fb2331e1ec1bffcf5469341af4fde040)), closes [#354](https://github.com/patchloom/patchloom/issues/354)
* add --whole-line, --range, and --collapse-blanks to replace ([#564](https://github.com/patchloom/patchloom/issues/564)) ([5651320](https://github.com/patchloom/patchloom/commit/56513207a0c7f7c18b3745825fc369eb04cc1271)), closes [#563](https://github.com/patchloom/patchloom/issues/563)
* add --word-boundary flag to prevent partial-word matches ([#657](https://github.com/patchloom/patchloom/issues/657)) ([91893e2](https://github.com/patchloom/patchloom/commit/91893e2cafc1f615904665e83cf7dabd12d6e8ba))
* add AST-aware operations using tree-sitter (20 languages) ([#658](https://github.com/patchloom/patchloom/issues/658)) ([17223e5](https://github.com/patchloom/patchloom/commit/17223e515a9e625999bc5dbff454b2ea2ec2b0df)), closes [#647](https://github.com/patchloom/patchloom/issues/647)
* add cargo-semver-checks CI and fix all rustdoc warnings ([#615](https://github.com/patchloom/patchloom/issues/615)) ([250dcb5](https://github.com/patchloom/patchloom/commit/250dcb52191b22ca3beda879715ac7000dd306a7)), closes [#612](https://github.com/patchloom/patchloom/issues/612) [#613](https://github.com/patchloom/patchloom/issues/613)
* add Claude Code and Aider agent drivers ([75a33c3](https://github.com/patchloom/patchloom/commit/75a33c3f0c6c990ac58d6c1e0111fba001ce2424))
* add Codex CLI and Cline agent drivers ([97281d7](https://github.com/patchloom/patchloom/commit/97281d72100a69c84ff44ce3b591633434a68683))
* add file.append operation and --format flag on write commands ([#667](https://github.com/patchloom/patchloom/issues/667)) ([9a57f06](https://github.com/patchloom/patchloom/commit/9a57f06d58ac979701a3bfda9b3a8c7c514cf814)), closes [#661](https://github.com/patchloom/patchloom/issues/661) [#662](https://github.com/patchloom/patchloom/issues/662)
* add inline examples to MCP tool descriptions and simplify bench prompts ([#479](https://github.com/patchloom/patchloom/issues/479)) ([fbd8336](https://github.com/patchloom/patchloom/commit/fbd83363b6a990b13034fa0929a545470693ae75))
* add MCP benchmark suite (make bench-mcp) ([#470](https://github.com/patchloom/patchloom/issues/470)) ([dc81fdd](https://github.com/patchloom/patchloom/commit/dc81fdd2d32f91e93abfa602d3a9d7bcf7206c0a))
* add patchloom explain command for human-readable plan descriptions ([f1a0056](https://github.com/patchloom/patchloom/commit/f1a00568cd19c90f7c800dbf627799a865d59b6d)), closes [#356](https://github.com/patchloom/patchloom/issues/356)
* add usage examples to --help output for all commands ([85bc1a6](https://github.com/patchloom/patchloom/commit/85bc1a6b655d76061c1b7e5750476a5c47a6ab33)), closes [#352](https://github.com/patchloom/patchloom/issues/352)
* add usage examples to MCP agent-rules output ([#471](https://github.com/patchloom/patchloom/issues/471)) ([e6eb618](https://github.com/patchloom/patchloom/commit/e6eb618a3b2b27837da3abe481344dec2a30d706))
* **api:** thread PathGuard through high-level api::* ([#749](https://github.com/patchloom/patchloom/issues/749) [#750](https://github.com/patchloom/patchloom/issues/750)) ([#752](https://github.com/patchloom/patchloom/issues/752)) ([ab5614f](https://github.com/patchloom/patchloom/commit/ab5614f6947d1eaba7faab235c573c125185fd7d))
* **ast:** add map, replace, impact, and diff subcommands ([#650](https://github.com/patchloom/patchloom/issues/650), [#653](https://github.com/patchloom/patchloom/issues/653), [#654](https://github.com/patchloom/patchloom/issues/654), [#655](https://github.com/patchloom/patchloom/issues/655)) ([#660](https://github.com/patchloom/patchloom/issues/660)) ([d4eef5a](https://github.com/patchloom/patchloom/commit/d4eef5a17db9891cabdfbd265cbabdfa2534c588))
* **ast:** add search, refs, and deps subcommands ([#649](https://github.com/patchloom/patchloom/issues/649), [#651](https://github.com/patchloom/patchloom/issues/651), [#652](https://github.com/patchloom/patchloom/issues/652)) ([#659](https://github.com/patchloom/patchloom/issues/659)) ([72eccb8](https://github.com/patchloom/patchloom/commit/72eccb83405e54ce92676c4be485ad1e0779c8b6))
* auto-install shell completions in patchloom init ([019e793](https://github.com/patchloom/patchloom/commit/019e7938ee64ac47c4fc31464cc95e69dd592bc6)), closes [#353](https://github.com/patchloom/patchloom/issues/353)
* benchmark reproducibility (README, dry-run, report, CI) ([fa96a98](https://github.com/patchloom/patchloom/commit/fa96a982973d1941b29a023325020077656a7f88)), closes [#346](https://github.com/patchloom/patchloom/issues/346)
* close [#573](https://github.com/patchloom/patchloom/issues/573) and [#574](https://github.com/patchloom/patchloom/issues/574) - complete API parity and edge case tests ([#576](https://github.com/patchloom/patchloom/issues/576)) ([d6fc1a9](https://github.com/patchloom/patchloom/commit/d6fc1a99fb1f36045bd309a4707d8f4a84919bb5))
* diff summary line after preview output ([3952718](https://github.com/patchloom/patchloom/commit/3952718285deb778fd7b3e71f4275d596d214822)), closes [#359](https://github.com/patchloom/patchloom/issues/359)
* enable MCP feature by default ([#502](https://github.com/patchloom/patchloom/issues/502)) ([7eb8750](https://github.com/patchloom/patchloom/commit/7eb87507e5b686a1d80391e50a97ce50abdd51a0))
* extract path containment into public module ([#609](https://github.com/patchloom/patchloom/issues/609)) ([d3d9ae2](https://github.com/patchloom/patchloom/commit/d3d9ae26e2b07c9867a3ac38461c637d84e6bd44))
* flexible AbsolutePathPolicy + PathGuard builder for library users ([#748](https://github.com/patchloom/patchloom/issues/748) [#749](https://github.com/patchloom/patchloom/issues/749) [#750](https://github.com/patchloom/patchloom/issues/750)) ([#751](https://github.com/patchloom/patchloom/issues/751)) ([bbab729](https://github.com/patchloom/patchloom/commit/bbab72955d83b49aed1188e9c2c6388b799d0efa)), closes [#746](https://github.com/patchloom/patchloom/issues/746)
* harden tx rollback and add three-way patch merge ([#587](https://github.com/patchloom/patchloom/issues/587)) ([db21982](https://github.com/patchloom/patchloom/commit/db2198222aa159d4b8b4874e14c4dbd399569909))
* make files module public and extract exec module ([#610](https://github.com/patchloom/patchloom/issues/610)) ([746701a](https://github.com/patchloom/patchloom/commit/746701a9030ac6dc81ce78ef1594e33bcfb8fe6f))
* mark all public types as #[non_exhaustive] for semver safety ([#624](https://github.com/patchloom/patchloom/issues/624)) ([b3592e2](https://github.com/patchloom/patchloom/commit/b3592e20ead71c62f6bc302bee432182447f0fed))
* MCP benchmark 11/11 via anti-CLI instructions and diagnostic logging ([#478](https://github.com/patchloom/patchloom/issues/478)) ([d2e776d](https://github.com/patchloom/patchloom/commit/d2e776d4d2abe4b42fb60ec464bc91976db1ac59))
* **mcp:** add batch_replace and batch_tidy homogeneous batch tools ([#486](https://github.com/patchloom/patchloom/issues/486)) ([73981b4](https://github.com/patchloom/patchloom/commit/73981b4a588766be1399f258c46692a46553e6bd))
* md.move-section -- move a heading section between files ([#554](https://github.com/patchloom/patchloom/issues/554)) ([d6f42e7](https://github.com/patchloom/patchloom/commit/d6f42e7e97db115d3506ab8295c4e261aee2f67e)), closes [#553](https://github.com/patchloom/patchloom/issues/553)
* op name aliases, consolidate doc_query, dynamic bench timeout ([#480](https://github.com/patchloom/patchloom/issues/480)) ([ffd0e3c](https://github.com/patchloom/patchloom/commit/ffd0e3c6fbf113b8ac712f32a4e3a2b0ac7a34cd))
* project config file (.patchloom.toml) for per-project defaults ([a02f71f](https://github.com/patchloom/patchloom/commit/a02f71fb1b051065803a127876d3f35098ab11ff)), closes [#355](https://github.com/patchloom/patchloom/issues/355)
* public Rust library API with thread safety, intent format, and fallback chain ([#530](https://github.com/patchloom/patchloom/issues/530)) ([093eb8b](https://github.com/patchloom/patchloom/commit/093eb8bc0abf4d567027fd9a726934943823e1e2))
* re-export EolMode from write module ([#611](https://github.com/patchloom/patchloom/issues/611)) ([fc604d9](https://github.com/patchloom/patchloom/commit/fc604d9b60963e73d1cef461c1cb1899648b0564))
* smart error recovery hints for no-match results ([fc3e7f3](https://github.com/patchloom/patchloom/commit/fc3e7f3510fd89c41c05708312621ac483a805f4)), closes [#357](https://github.com/patchloom/patchloom/issues/357)
* strengthen MCP agent-rules with tool selection guide ([#472](https://github.com/patchloom/patchloom/issues/472)) ([813d30f](https://github.com/patchloom/patchloom/commit/813d30f2862cc89371be795abe2d44eb9658a917))
* structured JSON APIs for batch and transaction MCP tools ([#473](https://github.com/patchloom/patchloom/issues/473)) ([84bed9f](https://github.com/patchloom/patchloom/commit/84bed9f89aa55c6e75c5c6143a4a9570e87b827b))
* support RELEASE_NOTES.md override for curated release descriptions ([#627](https://github.com/patchloom/patchloom/issues/627)) ([f0f92be](https://github.com/patchloom/patchloom/commit/f0f92be348c2371ad625770cd260092a077c12b8))
* tx search directory support, MCP lint-agents tool, example 08 smoke test ([6cf582b](https://github.com/patchloom/patchloom/commit/6cf582bf0fba079ecbf14b0a640d6110b8b6f32e))
* undo safety net with backup sessions ([4119e9a](https://github.com/patchloom/patchloom/commit/4119e9a02da3789aaf23f65db990b3836e98fd6a)), closes [#358](https://github.com/patchloom/patchloom/issues/358)


### Bug Fixes

* 4 Windows integration test failures ([3035e2a](https://github.com/patchloom/patchloom/commit/3035e2ae2e271c5d60a79faf3ba26f1df8feb24d))
* add AST and word_boundary to all operation surfaces ([#666](https://github.com/patchloom/patchloom/issues/666)) ([ff85bb7](https://github.com/patchloom/patchloom/commit/ff85bb756654dd2504b78242685c8b9b7658905f)), closes [#663](https://github.com/patchloom/patchloom/issues/663) [#664](https://github.com/patchloom/patchloom/issues/664) [#665](https://github.com/patchloom/patchloom/issues/665)
* add backup support to delete and rename commands ([cc8e8c2](https://github.com/patchloom/patchloom/commit/cc8e8c29827d86c37d0275b87cab685c457724cc))
* add benchmark result directories to .gitignore ([#500](https://github.com/patchloom/patchloom/issues/500)) ([9bdd383](https://github.com/patchloom/patchloom/commit/9bdd38319f7fe2713e4b22eea24fa99244a9d392))
* add error context to backup restore and rename cross-device paths ([#543](https://github.com/patchloom/patchloom/issues/543)) ([69018e7](https://github.com/patchloom/patchloom/commit/69018e784e9a5594b70000275167d15d67a1a0a0))
* add missing 'rename' to subcommand set, deduplicate driver helpers ([f0f7a37](https://github.com/patchloom/patchloom/commit/f0f7a37ca32ac87a95d6ab1bf7de3a30db34933f))
* add missing subcommands to agent driver subcommand set ([#444](https://github.com/patchloom/patchloom/issues/444)) ([4804b2d](https://github.com/patchloom/patchloom/commit/4804b2dbe1c76dd25eb8a55f52bead2927be855d))
* add test coverage and update install instructions for v0.1.0 ([#465](https://github.com/patchloom/patchloom/issues/465)) ([c42c7c1](https://github.com/patchloom/patchloom/commit/c42c7c1c2b726e95d64478f0c6656c79a5f46f18))
* add wasi crate to FOSSA false positive filter ([#510](https://github.com/patchloom/patchloom/issues/510)) ([1882060](https://github.com/patchloom/patchloom/commit/18820609dcd0fea3062e70a7e173f10836682464))
* address AI code quality findings in GrokDriver ([#453](https://github.com/patchloom/patchloom/issues/453)) ([1ecf4dc](https://github.com/patchloom/patchloom/commit/1ecf4dc79b45a1dbaa70e99df4c83bb3c0f8e1e5))
* agent bench file_ops collision and use focused agent-rules modes ([f86e02b](https://github.com/patchloom/patchloom/commit/f86e02b2ba1b3cab3eefe54e5453ce48c0432696))
* auto-sync PATCHLOOM.md on release-please version bumps ([#513](https://github.com/patchloom/patchloom/issues/513)) ([cb6cb1c](https://github.com/patchloom/patchloom/commit/cb6cb1c3dca42974c2230485d3a712dd3ac05b75)), closes [#512](https://github.com/patchloom/patchloom/issues/512)
* bench CI replace uses wrong --from flag syntax ([cedaea0](https://github.com/patchloom/patchloom/commit/cedaea0691cc478d02bc30bfa8d043266a8dcc42)), closes [#343](https://github.com/patchloom/patchloom/issues/343)
* **bench:** prefer newest binary, add per-tool MCP log reporting ([#489](https://github.com/patchloom/patchloom/issues/489)) ([3868408](https://github.com/patchloom/patchloom/commit/3868408960a3385ca3ec28709c7e05d73f26ce99))
* **bench:** use neutral tidy prompt so agents discover batch_tidy ([#490](https://github.com/patchloom/patchloom/issues/490)) ([9fb5e90](https://github.com/patchloom/patchloom/commit/9fb5e90ad8276a65710adc2b92c9d249a355372a))
* **ci:** add checkout step to release host job ([#498](https://github.com/patchloom/patchloom/issues/498)) ([3bb61d2](https://github.com/patchloom/patchloom/commit/3bb61d20e9b010a37d02eb3744cc12bda2c90ac0))
* **ci:** correct SBOM upload path for cargo-cyclonedx ([#462](https://github.com/patchloom/patchloom/issues/462)) ([07e7bd1](https://github.com/patchloom/patchloom/commit/07e7bd17054cb997f924efc43678c470d4b6149e))
* **ci:** disable fossa test until false positives are filtered ([#437](https://github.com/patchloom/patchloom/issues/437)) ([46e0e04](https://github.com/patchloom/patchloom/commit/46e0e04109f75cebd575117f2244b9169dae365e))
* **ci:** exclude securityscorecards.dev from lychee link checks ([#464](https://github.com/patchloom/patchloom/issues/464)) ([04ceac8](https://github.com/patchloom/patchloom/commit/04ceac8a98dee83ccabefc40bf879d5643c3e400))
* **ci:** make coverage badge step non-fatal when GIST_TOKEN missing ([#445](https://github.com/patchloom/patchloom/issues/445)) ([73c2e1e](https://github.com/patchloom/patchloom/commit/73c2e1e1b60ed141bbd0fff651bf0cdb93caa3de))
* **ci:** move FOSSA secret check from job-level to step-level ([#436](https://github.com/patchloom/patchloom/issues/436)) ([3f3be6f](https://github.com/patchloom/patchloom/commit/3f3be6fa1c19f35751f217877cb1cdf08b285ce4))
* **ci:** prevent transitive skip of release build jobs ([#496](https://github.com/patchloom/patchloom/issues/496)) ([fce0776](https://github.com/patchloom/patchloom/commit/fce0776bffed0a4e8649b7fc3dd979c920d9b86a))
* **ci:** remove dependabot[bot] from auto-approve actor list ([#648](https://github.com/patchloom/patchloom/issues/648)) ([677982d](https://github.com/patchloom/patchloom/commit/677982dae876dd9c3f1b2682af38d1657027381a))
* **ci:** remove duplicate release creation in cargo-dist workflow ([#492](https://github.com/patchloom/patchloom/issues/492)) ([21ece8c](https://github.com/patchloom/patchloom/commit/21ece8c2e2a541fe1bcf57cc144ab8c88fd13c9c))
* **ci:** resolve Scorecard findings for token permissions and pinned deps ([#438](https://github.com/patchloom/patchloom/issues/438)) ([877f1fe](https://github.com/patchloom/patchloom/commit/877f1fe5c46738f7eef329436dfcab8b6e5f1a39))
* **ci:** slim release manifest output to prevent silent GitHub Actions drop ([#494](https://github.com/patchloom/patchloom/issues/494)) ([88d5fda](https://github.com/patchloom/patchloom/commit/88d5fda3f22516915e66cf33f8a9d00335123ebd))
* **ci:** upload Sigstore attestation bundles to GitHub Releases ([#466](https://github.com/patchloom/patchloom/issues/466)) ([2496409](https://github.com/patchloom/patchloom/commit/2496409382227576dcb997ed0c5a0c995b571f4d))
* **ci:** use App token in update-branches to trigger CI on updated PRs ([#523](https://github.com/patchloom/patchloom/issues/523)) ([e51cdae](https://github.com/patchloom/patchloom/commit/e51cdae6ac200ac443ec1bc923b3c9c27c02a3e3))
* colored diff output, edge-case tests, and clearer error messages ([#468](https://github.com/patchloom/patchloom/issues/468)) ([2eb5e39](https://github.com/patchloom/patchloom/commit/2eb5e394c0124446f7ae796ac59de4872cdebfee))
* complete driver refactoring (2 missed call sites, restore Path imports) ([7f389f8](https://github.com/patchloom/patchloom/commit/7f389f876df79cadca03bec00ea86077fb2d7cca))
* correct pinned action SHAs in docs workflow ([#549](https://github.com/patchloom/patchloom/issues/549)) ([b1fabf6](https://github.com/patchloom/patchloom/commit/b1fabf6895ec73560d7d380c6bc6a5f82469741c))
* cross-platform backup paths for Windows drive letters ([334ecb4](https://github.com/patchloom/patchloom/commit/334ecb4a32db4e8bf21ced38c2e2f6acf6665062))
* **doc:** correct predicate syntax in doc select help text ([84471b9](https://github.com/patchloom/patchloom/commit/84471b96d5986a95a2d96d3f1c8532ce79d1b815))
* eliminate flaky validation tests caused by timestamp collision ([f112d97](https://github.com/patchloom/patchloom/commit/f112d97974e16797dec5cdc6ce7de608b61a807d))
* gate AstRename/AstReplace match arm behind cfg(feature = "ast") ([#680](https://github.com/patchloom/patchloom/issues/680)) ([ceea1f9](https://github.com/patchloom/patchloom/commit/ceea1f9e6669713d9697699d8dbd001296c242b9)), closes [#679](https://github.com/patchloom/patchloom/issues/679)
* guard ast cfg, execute_plan guard tests, tx smell clean (batch [#755](https://github.com/patchloom/patchloom/issues/755) follow-up) ([#763](https://github.com/patchloom/patchloom/issues/763)) ([d93e9d0](https://github.com/patchloom/patchloom/commit/d93e9d04f9fc625ddd08abf828b740d8adc16050))
* honor --format in tx + improve undo errors (MPI) ([#745](https://github.com/patchloom/patchloom/issues/745)) ([062a917](https://github.com/patchloom/patchloom/commit/062a91744792f4efb5ca81a0423065e865498304))
* ignore .lycheecache and add `make git-clean` (addresses tech-debt [#736](https://github.com/patchloom/patchloom/issues/736)) ([#741](https://github.com/patchloom/patchloom/issues/741)) ([b133614](https://github.com/patchloom/patchloom/commit/b1336145f52ace5d6cd222b70b25dad5185cf00e))
* improvement cycle (UTF-8 truncate, doc_set double-parse, docs freshness) ([#531](https://github.com/patchloom/patchloom/issues/531)) ([a8dffb9](https://github.com/patchloom/patchloom/commit/a8dffb9c8a5c1588dfa7b9a0f6d003772e41b6d4))
* improvement cycle 1 (create backup, tidy JSON, finalize ordering) ([#428](https://github.com/patchloom/patchloom/issues/428)) ([cabd164](https://github.com/patchloom/patchloom/commit/cabd164f38af7ab5f1ae5992edb0d98eca8cdc9e))
* improvement cycle 11 — config, schema, MCP tests, docs ([#568](https://github.com/patchloom/patchloom/issues/568)) ([ea4967b](https://github.com/patchloom/patchloom/commit/ea4967bc53f0d123fbdb6c9336a53f66638ab3be))
* improvement cycle 11b - docs, CI hardening ([#569](https://github.com/patchloom/patchloom/issues/569)) ([5041287](https://github.com/patchloom/patchloom/commit/5041287207d695f45e82200b063b39ae3e6f4159))
* improvement cycle 12 - Windows CI, fuzz CI matrix ([#572](https://github.com/patchloom/patchloom/issues/572)) ([c24792f](https://github.com/patchloom/patchloom/commit/c24792fe51a540c6afb2e8f66cf2f54648b561fe))
* improvement cycle 13 - tests, inline refactor, error context ([#575](https://github.com/patchloom/patchloom/issues/575)) ([6208177](https://github.com/patchloom/patchloom/commit/6208177ad64228b4278310f39a4f23ccab50068b))
* improvement cycle 14 - strengthen weak test assertions ([#577](https://github.com/patchloom/patchloom/issues/577)) ([2ba2396](https://github.com/patchloom/patchloom/commit/2ba2396ea310c7ccf78913dcfe1e82ca5610e311))
* improvement cycle 19 - PTY flush, MCP tests, doc updates ([#670](https://github.com/patchloom/patchloom/issues/670)) ([af289e9](https://github.com/patchloom/patchloom/commit/af289e9c76a9d119b1c12876d76400a99339d7b5))
* improvement cycle 2 (delete backup, tidy exit code tests) ([#429](https://github.com/patchloom/patchloom/issues/429)) ([50f58c5](https://github.com/patchloom/patchloom/commit/50f58c5fa9bbedf1059d1ee493267d15631c600a))
* improvement cycle 3 (backup consistency, test coverage) ([#430](https://github.com/patchloom/patchloom/issues/430)) ([8486726](https://github.com/patchloom/patchloom/commit/8486726b4e4a05a8f23f97250fce3794863f5552))
* improvement cycle 4 (MCP tests, doc dedup, error messages) ([#507](https://github.com/patchloom/patchloom/issues/507)) ([764c355](https://github.com/patchloom/patchloom/commit/764c3554c219ee7d5ca9c9098c73b0621ff90ad9))
* improvement cycle 5 (tx.rs refactoring, error path tests) ([#508](https://github.com/patchloom/patchloom/issues/508)) ([680b18b](https://github.com/patchloom/patchloom/commit/680b18bbd78f00a1eccaff7026b5292a178ebea9))
* improvement cycle 6 (doc_query validation, troubleshooting docs) ([#520](https://github.com/patchloom/patchloom/issues/520)) ([93d3fdf](https://github.com/patchloom/patchloom/commit/93d3fdf77957d0fa14dc9f358c39a402a2f0af6c))
* install lychee from GitHub releases on ubuntu-latest ([6c2d3bc](https://github.com/patchloom/patchloom/commit/6c2d3bc3361d2c44f3a923af4c417d6bd62f8a50))
* isolate Trivy from runner's broken Docker credential helper ([14734d2](https://github.com/patchloom/patchloom/commit/14734d26a81b5f1329f7fa5321d497d5ca7effc1))
* make release host job idempotent for release-please ([#511](https://github.com/patchloom/patchloom/issues/511)) ([2b6ae3b](https://github.com/patchloom/patchloom/commit/2b6ae3b2507282d2257906bc5c35a542ceb2e4dc))
* make unit tests portable in Docker and pseudo-TTY environments ([#579](https://github.com/patchloom/patchloom/issues/579)) ([591b4d8](https://github.com/patchloom/patchloom/commit/591b4d83db426ff7cea6c69926698e5bd3182d15))
* make update-readme portable across BSD and GNU sed ([3d60525](https://github.com/patchloom/patchloom/commit/3d60525ae2542aa8a276a84c598976842586e460)), closes [#360](https://github.com/patchloom/patchloom/issues/360)
* MCP validation parity, config boundary, empty file, cross-file md_move ([#712](https://github.com/patchloom/patchloom/issues/712)) ([9c37f01](https://github.com/patchloom/patchloom/commit/9c37f0180f578ab2ef809c3fa556446269ca82bf))
* **mcp:** remove batch/transaction tools for zero-failure agent benchmarks ([#481](https://github.com/patchloom/patchloom/issues/481)) ([1ea3849](https://github.com/patchloom/patchloom/commit/1ea3849df96b0f11a110e3b17c8abfd66fcfaeba))
* md move-section same-file path detection and cross-file --check mode ([#556](https://github.com/patchloom/patchloom/issues/556)) ([da76cc5](https://github.com/patchloom/patchloom/commit/da76cc5cb0ce1ecfee8027ba7b7d1c3d6a577bdf))
* md silent default mode, search empty-pattern guard, strengthen assertions ([#542](https://github.com/patchloom/patchloom/issues/542)) ([45d3239](https://github.com/patchloom/patchloom/commit/45d323976bdc19e4bb9d37f23ba60566f0dc43a9))
* md/doc --check produce stdout output and doc --json errors use structured JSON ([#546](https://github.com/patchloom/patchloom/issues/546)) ([819fb7c](https://github.com/patchloom/patchloom/commit/819fb7c1a2190e74445672a1dbb3c77f09496e9a)), closes [#544](https://github.com/patchloom/patchloom/issues/544) [#545](https://github.com/patchloom/patchloom/issues/545)
* move VS Code badge to distribution row to prevent 4-row wrap ([#643](https://github.com/patchloom/patchloom/issues/643)) ([3461e2d](https://github.com/patchloom/patchloom/commit/3461e2d67e0c4d3ab65a98c12fdac2c7a2156a56))
* parse release-please pr output as JSON ([#515](https://github.com/patchloom/patchloom/issues/515)) ([3215fcd](https://github.com/patchloom/patchloom/commit/3215fcdf2137ccf6a2243b7a8373d58a0f0ad94b))
* preserve single-file text format in tx search, add path-prefix assertions ([54f420f](https://github.com/patchloom/patchloom/commit/54f420f5d30e259027b88590a08eecba74ea85b1))
* prevent data corruption when backing up files outside project root ([be4bf78](https://github.com/patchloom/patchloom/commit/be4bf78606ab1281d427c7f1b411f46c7dda636e)), closes [#373](https://github.com/patchloom/patchloom/issues/373)
* propagate backup finalize errors instead of discarding them ([35d65f8](https://github.com/patchloom/patchloom/commit/35d65f8542f2e54c786ef22c0e20fe965d01b4e8))
* propagate read errors in file_create and extract inline conditional ([#533](https://github.com/patchloom/patchloom/issues/533)) ([26ab09c](https://github.com/patchloom/patchloom/commit/26ab09cca8c5a3229a4de6350137aded69e4ec1a))
* propagate YAML serialization error and remove unnecessary borrows in ops.rs ([#537](https://github.com/patchloom/patchloom/issues/537)) ([24e67f4](https://github.com/patchloom/patchloom/commit/24e67f40755606863add7d83468a28583a42f7d5))
* re-expose fallback and AST internals as public API for library consumers ([#677](https://github.com/patchloom/patchloom/issues/677)) ([c25ce76](https://github.com/patchloom/patchloom/commit/c25ce766b4d5605d2284136a964be27bb07cbc08))
* rebalance badge rows to 5-5-3 to prevent row 2 wrap ([#644](https://github.com/patchloom/patchloom/issues/644)) ([bdc5da0](https://github.com/patchloom/patchloom/commit/bdc5da03aaedc429dd7a257a210c68f16b0cabb4))
* remove bump-patch-for-minor-pre-major to align with semver-checks ([#672](https://github.com/patchloom/patchloom/issues/672)) ([f930c9b](https://github.com/patchloom/patchloom/commit/f930c9bc90d53a9ba466ebedf81bd9546c190305))
* remove dead test code in containment path guard ([#628](https://github.com/patchloom/patchloom/issues/628)) ([5e5b9e5](https://github.com/patchloom/patchloom/commit/5e5b9e5fa459dc60bcc124565471dd9debd4afb2))
* remove documentation field so crates.io auto-links to docs.rs ([#547](https://github.com/patchloom/patchloom/issues/547)) ([f6bbd10](https://github.com/patchloom/patchloom/commit/f6bbd10d30d60c6964d68a8d45d2c72ed14aaa1a))
* remove unused import and write bench summary to step summary ([bed246c](https://github.com/patchloom/patchloom/commit/bed246cea8c4a289956810fef3a77f54a9090e54))
* rename misleading concurrent MCP test and clean cosmetic GlobalFlags shadows ([#721](https://github.com/patchloom/patchloom/issues/721)) ([3a6918e](https://github.com/patchloom/patchloom/commit/3a6918e7c8e6fc25917503d9838a0d2d736b6cce))
* rename same-file detection via path canonicalization ([#557](https://github.com/patchloom/patchloom/issues/557)) ([a1b5573](https://github.com/patchloom/patchloom/commit/a1b5573a573744ebcd5806beae187e8e232ec5aa))
* replace broken shields.io badges with gist endpoints ([#578](https://github.com/patchloom/patchloom/issues/578)) ([23b14f3](https://github.com/patchloom/patchloom/commit/23b14f389a12c8d044cc79cb29ff6eb1b751f3de))
* replace retired VS Code Marketplace badge with gist endpoint ([#641](https://github.com/patchloom/patchloom/issues/641)) ([2b30ab6](https://github.com/patchloom/patchloom/commit/2b30ab6195377510f59c1bc6f4676218d27606b9))
* replace stale 'key' with 'selector' in all descriptions and docs ([ede2e1d](https://github.com/patchloom/patchloom/commit/ede2e1d903a8d463ce225f06194dd8c1134955b9))
* **replace:** include search path in no-match stderr message ([37f919a](https://github.com/patchloom/patchloom/commit/37f919a8b2254193b1d5872f9cfaf4514a5f4ec7))
* resolve 26 CodeQL Python quality findings ([#439](https://github.com/patchloom/patchloom/issues/439)) ([31a9d5d](https://github.com/patchloom/patchloom/commit/31a9d5d9745bae7b8027449ddc9e7951ff31ef89))
* resolve 5 open issues ([#409](https://github.com/patchloom/patchloom/issues/409)-[#413](https://github.com/patchloom/patchloom/issues/413)) ([75c8e82](https://github.com/patchloom/patchloom/commit/75c8e82afa9df5c38062571507cb1ee0ebdbdcb5)), closes [#410](https://github.com/patchloom/patchloom/issues/410) [#411](https://github.com/patchloom/patchloom/issues/411) [#412](https://github.com/patchloom/patchloom/issues/412)
* resolve cyclic imports and restore dynamic coverage badge ([#442](https://github.com/patchloom/patchloom/issues/442)) ([251287c](https://github.com/patchloom/patchloom/commit/251287c277f071af0eb8303de78901c511dc7cb2))
* resolve GitHub AI code quality findings ([#469](https://github.com/patchloom/patchloom/issues/469)) ([abfdbdb](https://github.com/patchloom/patchloom/commit/abfdbdbeec59cbb36ec8f5af5edb5497321a488d))
* resolve issues [#364](https://github.com/patchloom/patchloom/issues/364)-367 from Cycle 3 ([31e546b](https://github.com/patchloom/patchloom/commit/31e546b99cdb0ada383fbe976eea3afa6c067a87)), closes [#365](https://github.com/patchloom/patchloom/issues/365) [#366](https://github.com/patchloom/patchloom/issues/366) [#367](https://github.com/patchloom/patchloom/issues/367)
* resolve tech-debt [#691](https://github.com/patchloom/patchloom/issues/691), [#694](https://github.com/patchloom/patchloom/issues/694), [#708](https://github.com/patchloom/patchloom/issues/708) (clap optional, AST tests, fuzz) ([#714](https://github.com/patchloom/patchloom/issues/714)) ([e116430](https://github.com/patchloom/patchloom/commit/e1164304334e50e0971bce8a085229559d04ebbc))
* resolve tech-debt issues [#620](https://github.com/patchloom/patchloom/issues/620)-[#623](https://github.com/patchloom/patchloom/issues/623) ([#625](https://github.com/patchloom/patchloom/issues/625)) ([b031686](https://github.com/patchloom/patchloom/commit/b03168619872d77cf5963892aac728c725b93768)), closes [#621](https://github.com/patchloom/patchloom/issues/621) [#622](https://github.com/patchloom/patchloom/issues/622)
* reviewer follow-ups for 755-759 batch (ast cfg guards, md_move Apply-mode checks) ([#761](https://github.com/patchloom/patchloom/issues/761)) ([c7f56bf](https://github.com/patchloom/patchloom/commit/c7f56bf31a4b9848a5ce3b8b5e30bd769ab91d0b))
* run --format command in --confirm paths for all write commands ([#668](https://github.com/patchloom/patchloom/issues/668)) ([c884f75](https://github.com/patchloom/patchloom/commit/c884f753e29dfd3686ab4c394869ecdfab1bc4ee))
* run plan format/validate lifecycle on tx --confirm + batch cleanup (fixes [#744](https://github.com/patchloom/patchloom/issues/744)) ([#747](https://github.com/patchloom/patchloom/issues/747)) ([3a9a26c](https://github.com/patchloom/patchloom/commit/3a9a26c06f2c3d1ff049983b16feaa3015c97382))
* **schema:** add op field to md.move_section examples ([#600](https://github.com/patchloom/patchloom/issues/600)) ([9a816fe](https://github.com/patchloom/patchloom/commit/9a816fe955207ecfe322b9eb96232f474dee8d35))
* **selector:** reject ? prefix in predicate keys with helpful message ([723cae5](https://github.com/patchloom/patchloom/commit/723cae51a7c2fcdfc3e82435586476240fe9bf04)), closes [#403](https://github.com/patchloom/patchloom/issues/403)
* text and path matching bugs ([#685](https://github.com/patchloom/patchloom/issues/685), [#700](https://github.com/patchloom/patchloom/issues/700), [#701](https://github.com/patchloom/patchloom/issues/701)) ([#710](https://github.com/patchloom/patchloom/issues/710)) ([2f587d0](https://github.com/patchloom/patchloom/commit/2f587d0dbf94f184469675e98d134161cc6aeea9))
* transaction engine atomicity and rename-after-delete ([#696](https://github.com/patchloom/patchloom/issues/696), [#697](https://github.com/patchloom/patchloom/issues/697), [#698](https://github.com/patchloom/patchloom/issues/698)) ([#711](https://github.com/patchloom/patchloom/issues/711)) ([fe51c17](https://github.com/patchloom/patchloom/commit/fe51c17dd2200b9a245e97d71e5027b6ccb1bfe8))
* undo correctly restores files that were outside the project root ([5d4b397](https://github.com/patchloom/patchloom/commit/5d4b397ae61b15008a38dbfa1a1d50892282e88c))
* unique OPERATION_FAILED exit code, timestamp-based pruning, AST improvements ([#713](https://github.com/patchloom/patchloom/issues/713)) ([572fb08](https://github.com/patchloom/patchloom/commit/572fb0886465d289bca6987f1fb3fdd4cce83d80))
* update bench.yml upload-artifact to v7, add concurrency group ([4cbb7e9](https://github.com/patchloom/patchloom/commit/4cbb7e9cc62682af3fdb7dd88419013ef8dde52e))
* update MCP bench to use individual tool calls ([#570](https://github.com/patchloom/patchloom/issues/570)) ([655a1d2](https://github.com/patchloom/patchloom/commit/655a1d24b7d9e89c73d9f91a852957a2a8327681))
* update stale test counts in README and agent test docs ([d57bc18](https://github.com/patchloom/patchloom/commit/d57bc182d70f7802442ea87886c93bbc22269afd))
* use .intoto.jsonl extension for attestation bundles ([#467](https://github.com/patchloom/patchloom/issues/467)) ([7c88e80](https://github.com/patchloom/patchloom/commit/7c88e80e3a8a452421a99e883e95f358af17f504))
* use correct lychee release tag and asset name ([05a6d72](https://github.com/patchloom/patchloom/commit/05a6d722626336d93ac65e50d540b538c942eddd))
* use ghcr.io for Trivy DB to avoid GCR credential errors ([78d7b74](https://github.com/patchloom/patchloom/commit/78d7b74ffae79900cb78698f327dd743a9b77bf6))
* use nanosecond timestamps in backup sessions ([5e1962a](https://github.com/patchloom/patchloom/commit/5e1962a5de0b814a73740039a4962689d91527e7)), closes [#363](https://github.com/patchloom/patchloom/issues/363)
* use platform-appropriate absolute paths in containment tests ([#616](https://github.com/patchloom/patchloom/issues/616)) ([6a0bb6a](https://github.com/patchloom/patchloom/commit/6a0bb6ae7904de09ac2a3e64042c5c6495c20270))
* use streaming binary probe in tx dir search to avoid large allocations ([a05b639](https://github.com/patchloom/patchloom/commit/a05b639dd87ecbefd09efc22cebc79be3fcb14e0))
* use thread-local FORCE_RESTORE_FAIL for parallel tests ([#594](https://github.com/patchloom/patchloom/issues/594)) ([57b6f9b](https://github.com/patchloom/patchloom/commit/57b6f9bd00f123b8308ba2f81c90ee2a8ec33930))
* warn on invalid config values and clarify batch quoting ([#585](https://github.com/patchloom/patchloom/issues/585)) ([7803291](https://github.com/patchloom/patchloom/commit/7803291f7523c2d1dc684b73cd4148a3d6c74286))
* warn on malformed .patchloom.toml, add backup pruning tests and troubleshooting docs ([2e300d5](https://github.com/patchloom/patchloom/commit/2e300d523c315a7b388d3828e16736b81defbfed)), closes [#369](https://github.com/patchloom/patchloom/issues/369) [#371](https://github.com/patchloom/patchloom/issues/371) [#372](https://github.com/patchloom/patchloom/issues/372)
* Windows backup test failures (directory open + external path prefix) ([be64e12](https://github.com/patchloom/patchloom/commit/be64e1288de5f10335568623add9fc1bb1fc441b))
* wire prune_old_backups into backup session creation ([2709ce7](https://github.com/patchloom/patchloom/commit/2709ce7861c072850db1f08f759251f2853cad71))


### Performance Improvements

* cache canonicalized cwd in MCP server ([c0ef850](https://github.com/patchloom/patchloom/commit/c0ef850c9acf50fbea233c8d0b89218680918674))
* four targeted optimizations across hot paths ([3d0ab90](https://github.com/patchloom/patchloom/commit/3d0ab901b70d3704036c79cc551d6dcbfe100bf8))

## [0.4.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.3.0...patchloom-v0.4.0) (2026-06-21)

### Changed

* Restructured Cargo features for greater modularity and library reusability (primarily [#714](https://github.com/patchloom/patchloom/issues/714)):
  - Introduced the `cli` feature, making clap and related CLI machinery fully optional. This allows using patchloom as a pure library without pulling in CLI dependencies.
  - The previous coarse `core` feature has been replaced by a more granular model. Default is now `["cli", "mcp", "ast"]`. Users can select exactly the capabilities they need (or use `default-features = false` for a minimal footprint).
  - `full` now aliases to `["cli", "mcp", "ast"]`.
* Moved some types (e.g. `LintIssue`) out of `cmd::md` into `ops::md` (and re-exported via the public API) to make core editing functionality more directly reusable outside of command implementations.

### ⚠ BREAKING CHANGES

* The `core` feature no longer exists. Use explicit feature selection (`cli`, `mcp`, `ast`, `full`, or combinations) instead.
* The path `patchloom::cmd::md::LintIssue` has changed; it is now at `patchloom::ops::md::LintIssue` (re-exported publicly).

The goal of this work was to make more of the crate independently usable and reduce unnecessary dependencies for library consumers, even though the exact feature names and some public paths changed.

## [0.3.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.2.0...patchloom-v0.3.0) (2026-06-21)


### Features

* add --word-boundary flag to prevent partial-word matches ([#657](https://github.com/patchloom/patchloom/issues/657)) ([91893e2](https://github.com/patchloom/patchloom/commit/91893e2cafc1f615904665e83cf7dabd12d6e8ba))
* add AST-aware operations using tree-sitter (20 languages) ([#658](https://github.com/patchloom/patchloom/issues/658)) ([17223e5](https://github.com/patchloom/patchloom/commit/17223e515a9e625999bc5dbff454b2ea2ec2b0df)), closes [#647](https://github.com/patchloom/patchloom/issues/647)
* add file.append operation and --format flag on write commands ([#667](https://github.com/patchloom/patchloom/issues/667)) ([9a57f06](https://github.com/patchloom/patchloom/commit/9a57f06d58ac979701a3bfda9b3a8c7c514cf814)), closes [#661](https://github.com/patchloom/patchloom/issues/661) [#662](https://github.com/patchloom/patchloom/issues/662)
* **ast:** add map, replace, impact, and diff subcommands ([#650](https://github.com/patchloom/patchloom/issues/650), [#653](https://github.com/patchloom/patchloom/issues/653), [#654](https://github.com/patchloom/patchloom/issues/654), [#655](https://github.com/patchloom/patchloom/issues/655)) ([#660](https://github.com/patchloom/patchloom/issues/660)) ([d4eef5a](https://github.com/patchloom/patchloom/commit/d4eef5a17db9891cabdfbd265cbabdfa2534c588))
* **ast:** add search, refs, and deps subcommands ([#649](https://github.com/patchloom/patchloom/issues/649), [#651](https://github.com/patchloom/patchloom/issues/651), [#652](https://github.com/patchloom/patchloom/issues/652)) ([#659](https://github.com/patchloom/patchloom/issues/659)) ([72eccb8](https://github.com/patchloom/patchloom/commit/72eccb83405e54ce92676c4be485ad1e0779c8b6))


### Bug Fixes

* add AST and word_boundary to all operation surfaces ([#666](https://github.com/patchloom/patchloom/issues/666)) ([ff85bb7](https://github.com/patchloom/patchloom/commit/ff85bb756654dd2504b78242685c8b9b7658905f)), closes [#663](https://github.com/patchloom/patchloom/issues/663) [#664](https://github.com/patchloom/patchloom/issues/664) [#665](https://github.com/patchloom/patchloom/issues/665)
* **ci:** remove dependabot[bot] from auto-approve actor list ([#648](https://github.com/patchloom/patchloom/issues/648)) ([677982d](https://github.com/patchloom/patchloom/commit/677982dae876dd9c3f1b2682af38d1657027381a))
* improvement cycle 19 - PTY flush, MCP tests, doc updates ([#670](https://github.com/patchloom/patchloom/issues/670)) ([af289e9](https://github.com/patchloom/patchloom/commit/af289e9c76a9d119b1c12876d76400a99339d7b5))
* move VS Code badge to distribution row to prevent 4-row wrap ([#643](https://github.com/patchloom/patchloom/issues/643)) ([3461e2d](https://github.com/patchloom/patchloom/commit/3461e2d67e0c4d3ab65a98c12fdac2c7a2156a56))
* re-expose fallback and AST internals as public API for library consumers ([#677](https://github.com/patchloom/patchloom/issues/677)) ([c25ce76](https://github.com/patchloom/patchloom/commit/c25ce766b4d5605d2284136a964be27bb07cbc08))
* rebalance badge rows to 5-5-3 to prevent row 2 wrap ([#644](https://github.com/patchloom/patchloom/issues/644)) ([bdc5da0](https://github.com/patchloom/patchloom/commit/bdc5da03aaedc429dd7a257a210c68f16b0cabb4))
* remove bump-patch-for-minor-pre-major to align with semver-checks ([#672](https://github.com/patchloom/patchloom/issues/672)) ([f930c9b](https://github.com/patchloom/patchloom/commit/f930c9bc90d53a9ba466ebedf81bd9546c190305))
* replace retired VS Code Marketplace badge with gist endpoint ([#641](https://github.com/patchloom/patchloom/issues/641)) ([2b30ab6](https://github.com/patchloom/patchloom/commit/2b30ab6195377510f59c1bc6f4676218d27606b9))
* run --format command in --confirm paths for all write commands ([#668](https://github.com/patchloom/patchloom/issues/668)) ([c884f75](https://github.com/patchloom/patchloom/commit/c884f753e29dfd3686ab4c394869ecdfab1bc4ee))

## [0.2.0](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.7...patchloom-v0.2.0) (2026-06-18)


### ⚠ BREAKING CHANGES

* All public structs and enums in the API surface are now marked #[non_exhaustive]. External code that constructs these types via struct literals must use ..Default::default() or equivalent patterns. Serde deserialization (the primary construction path) is unaffected.

### Features

* add cargo-semver-checks CI and fix all rustdoc warnings ([#615](https://github.com/patchloom/patchloom/issues/615)) ([250dcb5](https://github.com/patchloom/patchloom/commit/250dcb52191b22ca3beda879715ac7000dd306a7)), closes [#612](https://github.com/patchloom/patchloom/issues/612) [#613](https://github.com/patchloom/patchloom/issues/613)
* extract path containment into public module ([#609](https://github.com/patchloom/patchloom/issues/609)) ([d3d9ae2](https://github.com/patchloom/patchloom/commit/d3d9ae26e2b07c9867a3ac38461c637d84e6bd44))
* harden tx rollback and add three-way patch merge ([#587](https://github.com/patchloom/patchloom/issues/587)) ([db21982](https://github.com/patchloom/patchloom/commit/db2198222aa159d4b8b4874e14c4dbd399569909))
* make files module public and extract exec module ([#610](https://github.com/patchloom/patchloom/issues/610)) ([746701a](https://github.com/patchloom/patchloom/commit/746701a9030ac6dc81ce78ef1594e33bcfb8fe6f))
* mark all public types as #[non_exhaustive] for semver safety ([#624](https://github.com/patchloom/patchloom/issues/624)) ([b3592e2](https://github.com/patchloom/patchloom/commit/b3592e20ead71c62f6bc302bee432182447f0fed))
* re-export EolMode from write module ([#611](https://github.com/patchloom/patchloom/issues/611)) ([fc604d9](https://github.com/patchloom/patchloom/commit/fc604d9b60963e73d1cef461c1cb1899648b0564))
* support RELEASE_NOTES.md override for curated release descriptions ([#627](https://github.com/patchloom/patchloom/issues/627)) ([f0f92be](https://github.com/patchloom/patchloom/commit/f0f92be348c2371ad625770cd260092a077c12b8))


### Bug Fixes

* remove dead test code in containment path guard ([#628](https://github.com/patchloom/patchloom/issues/628)) ([5e5b9e5](https://github.com/patchloom/patchloom/commit/5e5b9e5fa459dc60bcc124565471dd9debd4afb2))
* resolve tech-debt issues [#620](https://github.com/patchloom/patchloom/issues/620)-[#623](https://github.com/patchloom/patchloom/issues/623) ([#625](https://github.com/patchloom/patchloom/issues/625)) ([b031686](https://github.com/patchloom/patchloom/commit/b03168619872d77cf5963892aac728c725b93768)), closes [#621](https://github.com/patchloom/patchloom/issues/621) [#622](https://github.com/patchloom/patchloom/issues/622)
* **schema:** add op field to md.move_section examples ([#600](https://github.com/patchloom/patchloom/issues/600)) ([9a816fe](https://github.com/patchloom/patchloom/commit/9a816fe955207ecfe322b9eb96232f474dee8d35))
* use platform-appropriate absolute paths in containment tests ([#616](https://github.com/patchloom/patchloom/issues/616)) ([6a0bb6a](https://github.com/patchloom/patchloom/commit/6a0bb6ae7904de09ac2a3e64042c5c6495c20270))
* use thread-local FORCE_RESTORE_FAIL for parallel tests ([#594](https://github.com/patchloom/patchloom/issues/594)) ([57b6f9b](https://github.com/patchloom/patchloom/commit/57b6f9bd00f123b8308ba2f81c90ee2a8ec33930))
* warn on invalid config values and clarify batch quoting ([#585](https://github.com/patchloom/patchloom/issues/585)) ([7803291](https://github.com/patchloom/patchloom/commit/7803291f7523c2d1dc684b73cd4148a3d6c74286))

## [0.1.7](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.6...patchloom-v0.1.7) (2026-06-16)


### Features

* add --whole-line, --range, and --collapse-blanks to replace ([#564](https://github.com/patchloom/patchloom/issues/564)) ([5651320](https://github.com/patchloom/patchloom/commit/56513207a0c7f7c18b3745825fc369eb04cc1271)), closes [#563](https://github.com/patchloom/patchloom/issues/563)
* close [#573](https://github.com/patchloom/patchloom/issues/573) and [#574](https://github.com/patchloom/patchloom/issues/574) - complete API parity and edge case tests ([#576](https://github.com/patchloom/patchloom/issues/576)) ([d6fc1a9](https://github.com/patchloom/patchloom/commit/d6fc1a99fb1f36045bd309a4707d8f4a84919bb5))
* md.move-section -- move a heading section between files ([#554](https://github.com/patchloom/patchloom/issues/554)) ([d6f42e7](https://github.com/patchloom/patchloom/commit/d6f42e7e97db115d3506ab8295c4e261aee2f67e)), closes [#553](https://github.com/patchloom/patchloom/issues/553)


### Bug Fixes

* improvement cycle 11 — config, schema, MCP tests, docs ([#568](https://github.com/patchloom/patchloom/issues/568)) ([ea4967b](https://github.com/patchloom/patchloom/commit/ea4967bc53f0d123fbdb6c9336a53f66638ab3be))
* improvement cycle 11b - docs, CI hardening ([#569](https://github.com/patchloom/patchloom/issues/569)) ([5041287](https://github.com/patchloom/patchloom/commit/5041287207d695f45e82200b063b39ae3e6f4159))
* improvement cycle 12 - Windows CI, fuzz CI matrix ([#572](https://github.com/patchloom/patchloom/issues/572)) ([c24792f](https://github.com/patchloom/patchloom/commit/c24792fe51a540c6afb2e8f66cf2f54648b561fe))
* improvement cycle 13 - tests, inline refactor, error context ([#575](https://github.com/patchloom/patchloom/issues/575)) ([6208177](https://github.com/patchloom/patchloom/commit/6208177ad64228b4278310f39a4f23ccab50068b))
* improvement cycle 14 - strengthen weak test assertions ([#577](https://github.com/patchloom/patchloom/issues/577)) ([2ba2396](https://github.com/patchloom/patchloom/commit/2ba2396ea310c7ccf78913dcfe1e82ca5610e311))
* make unit tests portable in Docker and pseudo-TTY environments ([#579](https://github.com/patchloom/patchloom/issues/579)) ([591b4d8](https://github.com/patchloom/patchloom/commit/591b4d83db426ff7cea6c69926698e5bd3182d15))
* md move-section same-file path detection and cross-file --check mode ([#556](https://github.com/patchloom/patchloom/issues/556)) ([da76cc5](https://github.com/patchloom/patchloom/commit/da76cc5cb0ce1ecfee8027ba7b7d1c3d6a577bdf))
* rename same-file detection via path canonicalization ([#557](https://github.com/patchloom/patchloom/issues/557)) ([a1b5573](https://github.com/patchloom/patchloom/commit/a1b5573a573744ebcd5806beae187e8e232ec5aa))
* replace broken shields.io badges with gist endpoints ([#578](https://github.com/patchloom/patchloom/issues/578)) ([23b14f3](https://github.com/patchloom/patchloom/commit/23b14f389a12c8d044cc79cb29ff6eb1b751f3de))
* update MCP bench to use individual tool calls ([#570](https://github.com/patchloom/patchloom/issues/570)) ([655a1d2](https://github.com/patchloom/patchloom/commit/655a1d24b7d9e89c73d9f91a852957a2a8327681))

## [0.1.6](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.5...patchloom-v0.1.6) (2026-06-08)


### Features

* public Rust library API with thread safety, intent format, and fallback chain ([#530](https://github.com/patchloom/patchloom/issues/530)) ([093eb8b](https://github.com/patchloom/patchloom/commit/093eb8bc0abf4d567027fd9a726934943823e1e2))


### Bug Fixes

* add error context to backup restore and rename cross-device paths ([#543](https://github.com/patchloom/patchloom/issues/543)) ([69018e7](https://github.com/patchloom/patchloom/commit/69018e784e9a5594b70000275167d15d67a1a0a0))
* **ci:** use App token in update-branches to trigger CI on updated PRs ([#523](https://github.com/patchloom/patchloom/issues/523)) ([e51cdae](https://github.com/patchloom/patchloom/commit/e51cdae6ac200ac443ec1bc923b3c9c27c02a3e3))
* correct pinned action SHAs in docs workflow ([#549](https://github.com/patchloom/patchloom/issues/549)) ([b1fabf6](https://github.com/patchloom/patchloom/commit/b1fabf6895ec73560d7d380c6bc6a5f82469741c))
* improvement cycle (UTF-8 truncate, doc_set double-parse, docs freshness) ([#531](https://github.com/patchloom/patchloom/issues/531)) ([a8dffb9](https://github.com/patchloom/patchloom/commit/a8dffb9c8a5c1588dfa7b9a0f6d003772e41b6d4))
* md silent default mode, search empty-pattern guard, strengthen assertions ([#542](https://github.com/patchloom/patchloom/issues/542)) ([45d3239](https://github.com/patchloom/patchloom/commit/45d323976bdc19e4bb9d37f23ba60566f0dc43a9))
* md/doc --check produce stdout output and doc --json errors use structured JSON ([#546](https://github.com/patchloom/patchloom/issues/546)) ([819fb7c](https://github.com/patchloom/patchloom/commit/819fb7c1a2190e74445672a1dbb3c77f09496e9a)), closes [#544](https://github.com/patchloom/patchloom/issues/544) [#545](https://github.com/patchloom/patchloom/issues/545)
* propagate read errors in file_create and extract inline conditional ([#533](https://github.com/patchloom/patchloom/issues/533)) ([26ab09c](https://github.com/patchloom/patchloom/commit/26ab09cca8c5a3229a4de6350137aded69e4ec1a))
* propagate YAML serialization error and remove unnecessary borrows in ops.rs ([#537](https://github.com/patchloom/patchloom/issues/537)) ([24e67f4](https://github.com/patchloom/patchloom/commit/24e67f40755606863add7d83468a28583a42f7d5))
* remove documentation field so crates.io auto-links to docs.rs ([#547](https://github.com/patchloom/patchloom/issues/547)) ([f6bbd10](https://github.com/patchloom/patchloom/commit/f6bbd10d30d60c6964d68a8d45d2c72ed14aaa1a))

## [0.1.5](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.4...patchloom-v0.1.5) (2026-06-07)


### Bug Fixes

* improvement cycle 6 (doc_query validation, troubleshooting docs) ([#520](https://github.com/patchloom/patchloom/issues/520)) ([93d3fdf](https://github.com/patchloom/patchloom/commit/93d3fdf77957d0fa14dc9f358c39a402a2f0af6c))

## [0.1.4](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.3...patchloom-v0.1.4) (2026-06-07)


### Bug Fixes

* auto-sync PATCHLOOM.md on release-please version bumps ([#513](https://github.com/patchloom/patchloom/issues/513)) ([cb6cb1c](https://github.com/patchloom/patchloom/commit/cb6cb1c3dca42974c2230485d3a712dd3ac05b75)), closes [#512](https://github.com/patchloom/patchloom/issues/512)
* parse release-please pr output as JSON ([#515](https://github.com/patchloom/patchloom/issues/515)) ([3215fcd](https://github.com/patchloom/patchloom/commit/3215fcdf2137ccf6a2243b7a8373d58a0f0ad94b))

## [0.1.3](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.2...patchloom-v0.1.3) (2026-06-07)


### Bug Fixes

* add wasi crate to FOSSA false positive filter ([#510](https://github.com/patchloom/patchloom/issues/510)) ([1882060](https://github.com/patchloom/patchloom/commit/18820609dcd0fea3062e70a7e173f10836682464))
* improvement cycle 5 (tx.rs refactoring, error path tests) ([#508](https://github.com/patchloom/patchloom/issues/508)) ([680b18b](https://github.com/patchloom/patchloom/commit/680b18bbd78f00a1eccaff7026b5292a178ebea9))
* make release host job idempotent for release-please ([#511](https://github.com/patchloom/patchloom/issues/511)) ([2b6ae3b](https://github.com/patchloom/patchloom/commit/2b6ae3b2507282d2257906bc5c35a542ceb2e4dc))

## [0.1.2](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.1...patchloom-v0.1.2) (2026-06-07)


### Features

* enable MCP feature by default ([#502](https://github.com/patchloom/patchloom/issues/502)) ([7eb8750](https://github.com/patchloom/patchloom/commit/7eb87507e5b686a1d80391e50a97ce50abdd51a0))


### Bug Fixes

* add benchmark result directories to .gitignore ([#500](https://github.com/patchloom/patchloom/issues/500)) ([9bdd383](https://github.com/patchloom/patchloom/commit/9bdd38319f7fe2713e4b22eea24fa99244a9d392))
* improvement cycle 4 (MCP tests, doc dedup, error messages) ([#507](https://github.com/patchloom/patchloom/issues/507)) ([764c355](https://github.com/patchloom/patchloom/commit/764c3554c219ee7d5ca9c9098c73b0621ff90ad9))

## [0.1.1](https://github.com/patchloom/patchloom/compare/patchloom-v0.1.0...patchloom-v0.1.1) (2026-06-06)


### Features

* add --confirm flag for interactive preview-then-apply workflow ([c7c0796](https://github.com/patchloom/patchloom/commit/c7c07966fb2331e1ec1bffcf5469341af4fde040)), closes [#354](https://github.com/patchloom/patchloom/issues/354)
* add 7 missing batch operations and 2 MCP tools ([20c6ce5](https://github.com/patchloom/patchloom/commit/20c6ce542753a00f468572fc05fc4030dcec39a7)), closes [#219](https://github.com/patchloom/patchloom/issues/219) [#223](https://github.com/patchloom/patchloom/issues/223)
* add batch command for line-oriented multi-file edits ([0c446b9](https://github.com/patchloom/patchloom/commit/0c446b94b15a3222620dbfa508dcb60d491ba4df))
* add Claude Code and Aider agent drivers ([75a33c3](https://github.com/patchloom/patchloom/commit/75a33c3f0c6c990ac58d6c1e0111fba001ce2424))
* add Codex CLI and Cline agent drivers ([97281d7](https://github.com/patchloom/patchloom/commit/97281d72100a69c84ff44ce3b591633434a68683))
* add inline examples to MCP tool descriptions and simplify bench prompts ([#479](https://github.com/patchloom/patchloom/issues/479)) ([fbd8336](https://github.com/patchloom/patchloom/commit/fbd83363b6a990b13034fa0929a545470693ae75))
* add MCP benchmark suite (make bench-mcp) ([#470](https://github.com/patchloom/patchloom/issues/470)) ([dc81fdd](https://github.com/patchloom/patchloom/commit/dc81fdd2d32f91e93abfa602d3a9d7bcf7206c0a))
* add MCP server for structured tool calls ([d039043](https://github.com/patchloom/patchloom/commit/d0390431dfc8e0debf5a99c2347ee6b88244aa6a))
* add patchloom explain command for human-readable plan descriptions ([f1a0056](https://github.com/patchloom/patchloom/commit/f1a00568cd19c90f7c800dbf627799a865d59b6d)), closes [#356](https://github.com/patchloom/patchloom/issues/356)
* add usage examples to --help output for all commands ([85bc1a6](https://github.com/patchloom/patchloom/commit/85bc1a6b655d76061c1b7e5750476a5c47a6ab33)), closes [#352](https://github.com/patchloom/patchloom/issues/352)
* add usage examples to MCP agent-rules output ([#471](https://github.com/patchloom/patchloom/issues/471)) ([e6eb618](https://github.com/patchloom/patchloom/commit/e6eb618a3b2b27837da3abe481344dec2a30d706))
* **agent-rules:** add --mode and --platform flags, fix Windows quoting ([4743892](https://github.com/patchloom/patchloom/commit/47438921dc936b9a6d0d310226ff439357f79828)), closes [#256](https://github.com/patchloom/patchloom/issues/256) [#257](https://github.com/patchloom/patchloom/issues/257) [#258](https://github.com/patchloom/patchloom/issues/258)
* auto-install shell completions in patchloom init ([019e793](https://github.com/patchloom/patchloom/commit/019e7938ee64ac47c4fc31464cc95e69dd592bc6)), closes [#353](https://github.com/patchloom/patchloom/issues/353)
* benchmark reproducibility (README, dry-run, report, CI) ([fa96a98](https://github.com/patchloom/patchloom/commit/fa96a982973d1941b29a023325020077656a7f88)), closes [#346](https://github.com/patchloom/patchloom/issues/346)
* comment preservation for sequence-rooted YAML files ([b5ca605](https://github.com/patchloom/patchloom/commit/b5ca6058a35879df6903578054aedd78b642f78e)), closes [#208](https://github.com/patchloom/patchloom/issues/208)
* diff summary line after preview output ([3952718](https://github.com/patchloom/patchloom/commit/3952718285deb778fd7b3e71f4275d596d214822)), closes [#359](https://github.com/patchloom/patchloom/issues/359)
* MCP benchmark 11/11 via anti-CLI instructions and diagnostic logging ([#478](https://github.com/patchloom/patchloom/issues/478)) ([d2e776d](https://github.com/patchloom/patchloom/commit/d2e776d4d2abe4b42fb60ec464bc91976db1ac59))
* **mcp:** add batch_replace and batch_tidy homogeneous batch tools ([#486](https://github.com/patchloom/patchloom/issues/486)) ([73981b4](https://github.com/patchloom/patchloom/commit/73981b4a588766be1399f258c46692a46553e6bd))
* op name aliases, consolidate doc_query, dynamic bench timeout ([#480](https://github.com/patchloom/patchloom/issues/480)) ([ffd0e3c](https://github.com/patchloom/patchloom/commit/ffd0e3c6fbf113b8ac712f32a4e3a2b0ac7a34cd))
* preserve TOML comments and formatting during doc operations ([3b245e3](https://github.com/patchloom/patchloom/commit/3b245e30960224fab5d8c6991268477e540daa5b)), closes [#202](https://github.com/patchloom/patchloom/issues/202)
* project config file (.patchloom.toml) for per-project defaults ([a02f71f](https://github.com/patchloom/patchloom/commit/a02f71fb1b051065803a127876d3f35098ab11ff)), closes [#355](https://github.com/patchloom/patchloom/issues/355)
* smart error recovery hints for no-match results ([fc3e7f3](https://github.com/patchloom/patchloom/commit/fc3e7f3510fd89c41c05708312621ac483a805f4)), closes [#357](https://github.com/patchloom/patchloom/issues/357)
* strengthen MCP agent-rules with tool selection guide ([#472](https://github.com/patchloom/patchloom/issues/472)) ([813d30f](https://github.com/patchloom/patchloom/commit/813d30f2862cc89371be795abe2d44eb9658a917))
* structured JSON APIs for batch and transaction MCP tools ([#473](https://github.com/patchloom/patchloom/issues/473)) ([84bed9f](https://github.com/patchloom/patchloom/commit/84bed9f89aa55c6e75c5c6143a4a9570e87b827b))
* tx search directory support, MCP lint-agents tool, example 08 smoke test ([6cf582b](https://github.com/patchloom/patchloom/commit/6cf582bf0fba079ecbf14b0a640d6110b8b6f32e))
* undo safety net with backup sessions ([4119e9a](https://github.com/patchloom/patchloom/commit/4119e9a02da3789aaf23f65db990b3836e98fd6a)), closes [#358](https://github.com/patchloom/patchloom/issues/358)


### Bug Fixes

* 4 Windows integration test failures ([3035e2a](https://github.com/patchloom/patchloom/commit/3035e2ae2e271c5d60a79faf3ba26f1df8feb24d))
* add backup support to delete and rename commands ([cc8e8c2](https://github.com/patchloom/patchloom/commit/cc8e8c29827d86c37d0275b87cab685c457724cc))
* add command prefix to md and read error messages ([6a5fd88](https://github.com/patchloom/patchloom/commit/6a5fd8869e6bf5e44866486c4c61db1bb072c368))
* add missing 'rename' to subcommand set, deduplicate driver helpers ([f0f7a37](https://github.com/patchloom/patchloom/commit/f0f7a37ca32ac87a95d6ab1bf7de3a30db34933f))
* add missing subcommands to agent driver subcommand set ([#444](https://github.com/patchloom/patchloom/issues/444)) ([4804b2d](https://github.com/patchloom/patchloom/commit/4804b2dbe1c76dd25eb8a55f52bead2927be855d))
* add test coverage and update install instructions for v0.1.0 ([#465](https://github.com/patchloom/patchloom/issues/465)) ([c42c7c1](https://github.com/patchloom/patchloom/commit/c42c7c1c2b726e95d64478f0c6656c79a5f46f18))
* add tilde fence support to lint-agents code block detection ([4ad6256](https://github.com/patchloom/patchloom/commit/4ad62563c31a094f9b80c1e656d8e6018292674f))
* address AI code quality findings in GrokDriver ([#453](https://github.com/patchloom/patchloom/issues/453)) ([1ecf4dc](https://github.com/patchloom/patchloom/commit/1ecf4dc79b45a1dbaa70e99df4c83bb3c0f8e1e5))
* agent bench file_ops collision and use focused agent-rules modes ([f86e02b](https://github.com/patchloom/patchloom/commit/f86e02b2ba1b3cab3eefe54e5453ce48c0432696))
* batch tokenizer silently drops empty quoted strings ([2da3d3f](https://github.com/patchloom/patchloom/commit/2da3d3ffa76c4607ab7ed86a4195d1e83dc2b398))
* bench CI replace uses wrong --from flag syntax ([cedaea0](https://github.com/patchloom/patchloom/commit/cedaea0691cc478d02bc30bfa8d043266a8dcc42)), closes [#343](https://github.com/patchloom/patchloom/issues/343)
* **bench:** prefer newest binary, add per-tool MCP log reporting ([#489](https://github.com/patchloom/patchloom/issues/489)) ([3868408](https://github.com/patchloom/patchloom/commit/3868408960a3385ca3ec28709c7e05d73f26ce99))
* **bench:** use neutral tidy prompt so agents discover batch_tidy ([#490](https://github.com/patchloom/patchloom/issues/490)) ([9fb5e90](https://github.com/patchloom/patchloom/commit/9fb5e90ad8276a65710adc2b92c9d249a355372a))
* **ci:** correct SBOM upload path for cargo-cyclonedx ([#462](https://github.com/patchloom/patchloom/issues/462)) ([07e7bd1](https://github.com/patchloom/patchloom/commit/07e7bd17054cb997f924efc43678c470d4b6149e))
* **ci:** disable fossa test until false positives are filtered ([#437](https://github.com/patchloom/patchloom/issues/437)) ([46e0e04](https://github.com/patchloom/patchloom/commit/46e0e04109f75cebd575117f2244b9169dae365e))
* **ci:** exclude securityscorecards.dev from lychee link checks ([#464](https://github.com/patchloom/patchloom/issues/464)) ([04ceac8](https://github.com/patchloom/patchloom/commit/04ceac8a98dee83ccabefc40bf879d5643c3e400))
* **ci:** make coverage badge step non-fatal when GIST_TOKEN missing ([#445](https://github.com/patchloom/patchloom/issues/445)) ([73c2e1e](https://github.com/patchloom/patchloom/commit/73c2e1e1b60ed141bbd0fff651bf0cdb93caa3de))
* **ci:** move FOSSA secret check from job-level to step-level ([#436](https://github.com/patchloom/patchloom/issues/436)) ([3f3be6f](https://github.com/patchloom/patchloom/commit/3f3be6fa1c19f35751f217877cb1cdf08b285ce4))
* **ci:** resolve Scorecard findings for token permissions and pinned deps ([#438](https://github.com/patchloom/patchloom/issues/438)) ([877f1fe](https://github.com/patchloom/patchloom/commit/877f1fe5c46738f7eef329436dfcab8b6e5f1a39))
* **ci:** upload Sigstore attestation bundles to GitHub Releases ([#466](https://github.com/patchloom/patchloom/issues/466)) ([2496409](https://github.com/patchloom/patchloom/commit/2496409382227576dcb997ed0c5a0c995b571f4d))
* colored diff output, edge-case tests, and clearer error messages ([#468](https://github.com/patchloom/patchloom/issues/468)) ([2eb5e39](https://github.com/patchloom/patchloom/commit/2eb5e394c0124446f7ae796ac59de4872cdebfee))
* complete driver refactoring (2 missed call sites, restore Path imports) ([7f389f8](https://github.com/patchloom/patchloom/commit/7f389f876df79cadca03bec00ea86077fb2d7cca))
* cross-platform backup paths for Windows drive letters ([334ecb4](https://github.com/patchloom/patchloom/commit/334ecb4a32db4e8bf21ced38c2e2f6acf6665062))
* doc append/prepend respect --quiet flag; add batch example ([3aade73](https://github.com/patchloom/patchloom/commit/3aade731c9d95abb8386796bf3073c543e78fc3c))
* **doc:** correct predicate syntax in doc select help text ([84471b9](https://github.com/patchloom/patchloom/commit/84471b96d5986a95a2d96d3f1c8532ce79d1b815))
* eliminate flaky validation tests caused by timestamp collision ([f112d97](https://github.com/patchloom/patchloom/commit/f112d97974e16797dec5cdc6ce7de608b61a807d))
* enable all integration tests on Windows ([74c4350](https://github.com/patchloom/patchloom/commit/74c4350ed0de45f2a0818b01240cee13c58dc9de)), closes [#218](https://github.com/patchloom/patchloom/issues/218)
* enable serde_json preserve_order to maintain JSON key ordering ([f5727a8](https://github.com/patchloom/patchloom/commit/f5727a826a97dd99cfc386d01039c6e51ce5955c))
* gate shell helpers with cfg(not(windows)) ([4c666ca](https://github.com/patchloom/patchloom/commit/4c666ca22a31d572e9c1dfcb1998b9799490bd58))
* improvement cycle 1 (create backup, tidy JSON, finalize ordering) ([#428](https://github.com/patchloom/patchloom/issues/428)) ([cabd164](https://github.com/patchloom/patchloom/commit/cabd164f38af7ab5f1ae5992edb0d98eca8cdc9e))
* improvement cycle 2 (delete backup, tidy exit code tests) ([#429](https://github.com/patchloom/patchloom/issues/429)) ([50f58c5](https://github.com/patchloom/patchloom/commit/50f58c5fa9bbedf1059d1ee493267d15631c600a))
* improvement cycle 3 (backup consistency, test coverage) ([#430](https://github.com/patchloom/patchloom/issues/430)) ([8486726](https://github.com/patchloom/patchloom/commit/8486726b4e4a05a8f23f97250fce3794863f5552))
* install lychee from GitHub releases on ubuntu-latest ([6c2d3bc](https://github.com/patchloom/patchloom/commit/6c2d3bc3361d2c44f3a923af4c417d6bd62f8a50))
* isolate Trivy from runner's broken Docker credential helper ([14734d2](https://github.com/patchloom/patchloom/commit/14734d26a81b5f1329f7fa5321d497d5ca7effc1))
* lint-agents skips dangerous commands inside code fences and inline code ([21ba873](https://github.com/patchloom/patchloom/commit/21ba873a633f5d1db40917865c1f34f225b44cc4))
* make update-readme portable across BSD and GNU sed ([3d60525](https://github.com/patchloom/patchloom/commit/3d60525ae2542aa8a276a84c598976842586e460)), closes [#360](https://github.com/patchloom/patchloom/issues/360)
* MCP batch test and enable MCP integration tests on all platforms ([ddff787](https://github.com/patchloom/patchloom/commit/ddff787670084014247965075dcbb3cc49a14a29))
* **mcp:** remove batch/transaction tools for zero-failure agent benchmarks ([#481](https://github.com/patchloom/patchloom/issues/481)) ([1ea3849](https://github.com/patchloom/patchloom/commit/1ea3849df96b0f11a110e3b17c8abfd66fcfaeba))
* md command errors now include the file path ([41b4533](https://github.com/patchloom/patchloom/commit/41b453390a635b9e11ead35349efe3e5a637a2b2))
* plan schema version, batch op limit, test hardening ([1c9b1a5](https://github.com/patchloom/patchloom/commit/1c9b1a573f02d1122fec210b94130fc843383b4e))
* preserve single-file text format in tx search, add path-prefix assertions ([54f420f](https://github.com/patchloom/patchloom/commit/54f420f5d30e259027b88590a08eecba74ea85b1))
* preserve YAML comments on array-resizing doc operations ([e8e1bfb](https://github.com/patchloom/patchloom/commit/e8e1bfbd7a71eb86fe4d980c0a055a01500c0c4b))
* prevent data corruption when backing up files outside project root ([be4bf78](https://github.com/patchloom/patchloom/commit/be4bf78606ab1281d427c7f1b411f46c7dda636e)), closes [#373](https://github.com/patchloom/patchloom/issues/373)
* propagate backup finalize errors instead of discarding them ([35d65f8](https://github.com/patchloom/patchloom/commit/35d65f8542f2e54c786ef22c0e20fe965d01b4e8))
* reject --nth 0 in replace and tx replace operations ([e025eaf](https://github.com/patchloom/patchloom/commit/e025eafd1369f51cf805b310654dc558f27f713b))
* reject invalid normalize_eol values and surface doc append/prepend errors ([b17bce8](https://github.com/patchloom/patchloom/commit/b17bce82759bc65627648175eb8dd79f4c9a05ae))
* remove unused import and write bench summary to step summary ([bed246c](https://github.com/patchloom/patchloom/commit/bed246cea8c4a289956810fef3a77f54a9090e54))
* rename command read_to_string now includes file path in errors ([9664b29](https://github.com/patchloom/patchloom/commit/9664b29c5b02d0ee652d9771090c3f2499d3fa1e))
* replace stale 'key' with 'selector' in all descriptions and docs ([ede2e1d](https://github.com/patchloom/patchloom/commit/ede2e1d903a8d463ce225f06194dd8c1134955b9))
* replace unwrap() with proper error in batch temp path ([fe2ed28](https://github.com/patchloom/patchloom/commit/fe2ed286f9eb4d4b2d886246ebc3c0f1613526f0))
* **replace:** include search path in no-match stderr message ([37f919a](https://github.com/patchloom/patchloom/commit/37f919a8b2254193b1d5872f9cfaf4514a5f4ec7))
* resolve 26 CodeQL Python quality findings ([#439](https://github.com/patchloom/patchloom/issues/439)) ([31a9d5d](https://github.com/patchloom/patchloom/commit/31a9d5d9745bae7b8027449ddc9e7951ff31ef89))
* resolve 5 open issues ([#409](https://github.com/patchloom/patchloom/issues/409)-[#413](https://github.com/patchloom/patchloom/issues/413)) ([75c8e82](https://github.com/patchloom/patchloom/commit/75c8e82afa9df5c38062571507cb1ee0ebdbdcb5)), closes [#410](https://github.com/patchloom/patchloom/issues/410) [#411](https://github.com/patchloom/patchloom/issues/411) [#412](https://github.com/patchloom/patchloom/issues/412)
* resolve cyclic imports and restore dynamic coverage badge ([#442](https://github.com/patchloom/patchloom/issues/442)) ([251287c](https://github.com/patchloom/patchloom/commit/251287c277f071af0eb8303de78901c511dc7cb2))
* resolve GitHub AI code quality findings ([#469](https://github.com/patchloom/patchloom/issues/469)) ([abfdbdb](https://github.com/patchloom/patchloom/commit/abfdbdbeec59cbb36ec8f5af5edb5497321a488d))
* resolve issues [#364](https://github.com/patchloom/patchloom/issues/364)-367 from Cycle 3 ([31e546b](https://github.com/patchloom/patchloom/commit/31e546b99cdb0ada383fbe976eea3afa6c067a87)), closes [#365](https://github.com/patchloom/patchloom/issues/365) [#366](https://github.com/patchloom/patchloom/issues/366) [#367](https://github.com/patchloom/patchloom/issues/367)
* resolve YAML merge keys (&lt;&lt;) during doc operations ([85f3e32](https://github.com/patchloom/patchloom/commit/85f3e32670b19fd50e015483c98fae62f97425f9)), closes [#203](https://github.com/patchloom/patchloom/issues/203)
* **selector:** reject ? prefix in predicate keys with helpful message ([723cae5](https://github.com/patchloom/patchloom/commit/723cae51a7c2fcdfc3e82435586476240fe9bf04)), closes [#403](https://github.com/patchloom/patchloom/issues/403)
* spec compliance fixes and test coverage for MPI Cycle 5 ([52ac410](https://github.com/patchloom/patchloom/commit/52ac410898fc08d74e44d24e442899f038bfdb62))
* undo correctly restores files that were outside the project root ([5d4b397](https://github.com/patchloom/patchloom/commit/5d4b397ae61b15008a38dbfa1a1d50892282e88c))
* update bench.yml upload-artifact to v7, add concurrency group ([4cbb7e9](https://github.com/patchloom/patchloom/commit/4cbb7e9cc62682af3fdb7dd88419013ef8dde52e))
* update stale test counts in README and agent test docs ([d57bc18](https://github.com/patchloom/patchloom/commit/d57bc182d70f7802442ea87886c93bbc22269afd))
* update-readme uses --all-features for accurate counts ([bf2f447](https://github.com/patchloom/patchloom/commit/bf2f447174a145471b6a52b77aeac66540fde64f))
* use .intoto.jsonl extension for attestation bundles ([#467](https://github.com/patchloom/patchloom/issues/467)) ([7c88e80](https://github.com/patchloom/patchloom/commit/7c88e80e3a8a452421a99e883e95f358af17f504))
* use correct lychee release tag and asset name ([05a6d72](https://github.com/patchloom/patchloom/commit/05a6d722626336d93ac65e50d540b538c942eddd))
* use ghcr.io for Trivy DB to avoid GCR credential errors ([78d7b74](https://github.com/patchloom/patchloom/commit/78d7b74ffae79900cb78698f327dd743a9b77bf6))
* use nanosecond timestamps in backup sessions ([5e1962a](https://github.com/patchloom/patchloom/commit/5e1962a5de0b814a73740039a4962689d91527e7)), closes [#363](https://github.com/patchloom/patchloom/issues/363)
* use streaming binary probe in tx dir search to avoid large allocations ([a05b639](https://github.com/patchloom/patchloom/commit/a05b639dd87ecbefd09efc22cebc79be3fcb14e0))
* warn on malformed .patchloom.toml, add backup pruning tests and troubleshooting docs ([2e300d5](https://github.com/patchloom/patchloom/commit/2e300d523c315a7b388d3828e16736b81defbfed)), closes [#369](https://github.com/patchloom/patchloom/issues/369) [#371](https://github.com/patchloom/patchloom/issues/371) [#372](https://github.com/patchloom/patchloom/issues/372)
* Windows backup test failures (directory open + external path prefix) ([be64e12](https://github.com/patchloom/patchloom/commit/be64e1288de5f10335568623add9fc1bb1fc441b))
* Windows CI test failures ([b32fa8d](https://github.com/patchloom/patchloom/commit/b32fa8dfcb92c3ef431689483d473e42c87f4471))
* Windows CI timeout in large-stderr validation test ([17efd15](https://github.com/patchloom/patchloom/commit/17efd157649c8d8faa3326151234b112cbf28999))
* Windows path colon in files_with_matches test ([8722360](https://github.com/patchloom/patchloom/commit/87223601d1381afbe98958d9d3a59774617678a5))
* wire prune_old_backups into backup session creation ([2709ce7](https://github.com/patchloom/patchloom/commit/2709ce7861c072850db1f08f759251f2853cad71))
* YAML CST safety net for array length changes, add parse validity checks ([24e4de0](https://github.com/patchloom/patchloom/commit/24e4de021e020b3da7fc1c2ab9bee8889a566819)), closes [#209](https://github.com/patchloom/patchloom/issues/209) [#210](https://github.com/patchloom/patchloom/issues/210) [#211](https://github.com/patchloom/patchloom/issues/211)


### Performance Improvements

* cache canonicalized cwd in MCP server ([c0ef850](https://github.com/patchloom/patchloom/commit/c0ef850c9acf50fbea233c8d0b89218680918674))
* cache parsed serde_json::Value in tx to avoid redundant parse-serialize cycles ([7812df2](https://github.com/patchloom/patchloom/commit/7812df247ef8468255f161090e92dfaa648c3e6b)), closes [#250](https://github.com/patchloom/patchloom/issues/250)
* four targeted optimizations across hot paths ([3d0ab90](https://github.com/patchloom/patchloom/commit/3d0ab901b70d3704036c79cc551d6dcbfe100bf8))
* reduce allocations across replace, search, doc ops, diff, and selector ([5543443](https://github.com/patchloom/patchloom/commit/5543443a25147a9df4d37c8715eb0639648045d3))
* trim agent_rules.md from 102 to 40 lines (71% smaller) ([cecbc18](https://github.com/patchloom/patchloom/commit/cecbc18d08373b8169d1e9be1a76a28e716b215e))
* use parallel file walking for directory traversal ([4a68a85](https://github.com/patchloom/patchloom/commit/4a68a85347151d5961078cc2548a1782f291ebe6)), closes [#249](https://github.com/patchloom/patchloom/issues/249)

## [0.1.0] - 2026-06-04

### Security

- Fixed external path traversal bypass in `undo --apply` restore logic: crafted `__external__/../..` manifest entries could overwrite files outside the project root
- Added syntactic path traversal validation to undo restore paths
- Added `validate_path_resolved` symlink check to all 16 MCP write handlers

### Commands

19 commands (including `mcp-server`, enabled by default) covering search, structured editing, batching, and file operations:

- **search** / **replace** - Literal and regex search/replace across files, with context lines, `--nth`, `--case-insensitive`, `--insert-before`/`--insert-after`, `--assert-count`, and `--if-exists` for idempotent runs
- **doc** - Parser-backed JSON, YAML, and TOML editing (get, set, delete, merge, append, prepend, update, move, ensure, delete-where, select, flatten, diff). Preserves comments and formatting in YAML and TOML
- **md** - Heading-aware markdown editing (replace-section, insert-after/before-heading, upsert-bullet, table-append, dedupe-headings, lint-agents)
- **tx** - Atomic multi-file transactions with 23 operation types, format/validate lifecycle, strict rollback mode, and YAML/TOML plan format support
- **batch** - Line-oriented multi-operation syntax for quick multi-file edits without JSON
- **patch** - Apply or check unified diffs with fuzz matching
- **create** / **delete** / **rename** - File lifecycle operations with `--apply`/`--check`/`--force` modes. Rename handles binary files natively via `fs::rename`
- **read** / **status** - File inspection and git working-tree status
- **mcp-server** - MCP protocol server exposing all operations as structured tool calls
- **agent-rules** / **completions** - Generate AI agent instructions or shell completions

### Structured file safety

- YAML and TOML edits preserve inline comments, section comments, and formatting (CST-level editing)
- JSON/YAML/TOML mutations are parser-backed; output is always valid
- Sequence-rooted YAML files are handled correctly (falls back to non-preserving serialization when root is not a mapping)
- `doc` operations include depth guard (128 levels) on deep merge to prevent stack overflow
- All file writes go through atomic write (tempfile + rename) for crash safety

### Batching and transactions

- `tx` plans support `format` and `validate` lifecycle arrays with configurable timeouts
- `strict` mode reverts all writes on format/validate failure (exit code 7)
- `read` and `search` operations in tx plans for inspect-then-edit workflows in a single call
- `batch` provides simpler line-oriented syntax covering 20 operation types
- Operation ordering is well-defined: last write wins, delete-then-create works, each op sees prior results
- CLI `tx` validates plan `cwd` is a directory, returning PARSE_ERROR instead of confusing OS errors
- Relative plan `cwd` values resolve from invocation root, matching MCP behavior
- Lifecycle shell commands (format/validate) now capture first 512 bytes of stderr in error output
- Lifecycle failure messages include the working directory (`cwd: .` or `cwd: nested`)

### Correctness fixes

- `file.create` after `file.delete` in the same tx plan no longer silently loses the file
- Empty `--from` in replace/tx is rejected instead of inserting between every character
- tx replace with conflicting fields (`to` + `insert_before`) returns PARSE_ERROR
- tx replace missing all output fields returns PARSE_ERROR instead of silently deleting
- Replace-only tx plans with zero matches return NO_MATCHES (exit 3) instead of SUCCESS
- tx glob replace no longer buffers non-matching files into pending state
- `create --check` verifies parent directory exists (non-force mode)
- Race-free file creation via `File::create_new` for `create --apply` and tx `file.create`
- Fixed `read_file_content` double-join bug when transaction cwd is relative
- `create` command: backup finalize was called before the atomic write, producing a backup for a change that had not yet happened; finalize now runs after the write succeeds
- `create` command now creates backup sessions before writing, enabling `undo --apply` to remove or restore files created with `create --apply`

### Output and diagnostics

- `--json` structured output on all commands including tx error paths
- `--jsonl` streaming output for search and read
- Explicit `error_kind` values in tx JSON output (parse_error, rollback, validation_failed, format_failed)
- Stderr diagnostics for silently skipped files in search, replace, and tx glob
- File path context in doc operation error messages
- Improved doc command error messages to list supported file extensions
- `tidy fix` now emits structured JSON/JSONL output when `--json` or `--jsonl` is active, matching other write commands

### MCP server

- MCP `search_files` tool exposes `invert_match` and `assert_count` parameters, matching CLI and tx feature parity
- MCP `search_files`, `replace_text`, and `fix_whitespace` tool descriptions document text-file semantics (binary and invalid UTF-8 files are skipped)
- MCP `transaction` validates relative `cwd` resolves to a directory, not a file
- Cached canonicalized cwd at startup, eliminating redundant `realpath` syscall per tool invocation
- Consolidated `validate_path_contained` + `validate_path_resolved` into single `check_path` method, preventing partial validation
- Shared `resolve_plan_cwd` function deduplicates CLI and MCP cwd resolution

### Testing and benchmarks

- 1100+ tests verified on Grok 4.3, GPT-5.4, and Claude Opus 4.6
- Agent integration tests: 19 scenarios with invocation-capture shim
- 5 fuzz targets: selector parse, patch parse, patch apply, batch tokenize, selector eval
- CLI benchmarks vs native tools (grep, sed, jq) using hyperfine
- Agent A/B benchmarks measuring duration, tool calls, and success rate

### Internal improvements

- Extracted shared tx execution core (`execute_and_collect`, `run_lifecycle`) eliminating ~190 lines of duplication
- Extracted `backup_write_files` helper, refactored 5 call sites across replace, patch, and tidy commands
- Extracted `apply_replacements` helper in replace command, deduplicating backup+write block
- Extracted `with_doc_mutation` helper in doc command, eliminating 9x load/clone/serialize/write boilerplate
- Extracted `compile_replace_regex` shared helper

### Infrastructure

- MSRV: Rust 1.95+
- License: MIT OR Apache-2.0
- CI: fmt, clippy, tests, MSRV check, dependency audit, doc freshness checks, code coverage, Codecov upload
- CI: benchmark summary table with 90-day artifact retention and cross-run regression detection (20% threshold, 2ms minimum)
- `make check` runs the full gate locally, including generated doc freshness

### Documentation

- Documented column offset semantics in search JSON output
- Added `init` command to README Commands table
- Documented stderr capture and cwd context in lifecycle failure output (reference docs, quickstart)
- Added `cargo check --all-targets` to CONTRIBUTING.md for default-feature build verification

[Unreleased]: https://github.com/patchloom/patchloom/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/patchloom/patchloom/releases/tag/v0.1.0
