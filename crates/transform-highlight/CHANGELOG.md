# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/lsdocs/lsdocs-transform-highlight/compare/lsdocs-transform-highlight/v0.1.0...lsdocs-transform-highlight/v0.2.0) - 2027-01-01

### Added

- [**breaking**] highlighted code is tokens ([#24](https://github.com/lsdocs/lsdocs-transform-highlight/pull/24))
- the lsdocs-transform-highlight executable ([#19](https://github.com/lsdocs/lsdocs-transform-highlight/pull/19))
- [**breaking**] new stage names ([#17](https://github.com/lsdocs/lsdocs-transform-highlight/pull/17))

### Fixed

- a README for the PyPI package ([#20](https://github.com/lsdocs/lsdocs-transform-highlight/pull/20))

### Other

- bump lsdocs-plugin-sdk (protocol 0.10.0) ([#23](https://github.com/lsdocs/lsdocs-transform-highlight/pull/23))
- bump lsdocs-plugin-sdk (protocol 0.9.0) ([#22](https://github.com/lsdocs/lsdocs-transform-highlight/pull/22))
- declare hooks ([#14](https://github.com/lsdocs/lsdocs-transform-highlight/pull/14))

## [0.1.0](https://github.com/lsdocs/lsdocs-transform-highlight/releases/tag/lsdocs-transform-highlight/v0.1.0) - 2026-11-22

### Added

- release automation ([#3](https://github.com/lsdocs/lsdocs-transform-highlight/pull/3))
- *(host)* plugin settings in .config/ (Phase 13)
- *(host)* result dependencies and site/parse (Phase 12a)
- content-hash build cache (Phase 7b)
- highlight code blocks with transform-highlight (Phase 6c)

### Fixed

- settings of the wrong kind are errors; stale options wording

### Other

- plugin settings in .config/
- *(protocol)* rename pipeline methods (Phase 13)
- deny unwrap, expect and panic outside tests
- use ASCII in comments and docs; plan parser-neutral cross-references
