# Repository-local agent skills

Codex discovers project skills under `.agents/skills/<name>/SKILL.md`. The
vendored files are available offline after cloning RustySync. Each skill
retains its upstream MIT license; those licenses do not license RustySync
itself. Update intentionally, not as part of routine app builds.

| Skill | Upstream snapshot |
|---|---|
| UI/UX Pro Max | [nextlevelbuilder/ui-ux-pro-max-skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/tree/b8120d26abb98dd435d8fdc47f780e44475b357b/.claude/skills/ui-ux-pro-max), commit `b8120d26abb98dd435d8fdc47f780e44475b357b` (the same snapshot used for RustySync's design) |
| Ponytail, Ponytail Review, Ponytail Audit | [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail/tree/c01848810e995f356b91dfcf5d1d24fa8c5dda67/skills), commit `c01848810e995f356b91dfcf5d1d24fa8c5dda67` |

The UI skill includes its original references, local Python scripts, catalog
data and upstream tests. Use Python 3 to run its search commands; do not
install a separate CLI or send private project data to a remote service just
to search the local design catalog. See `AGENTS.md` for how these skills fit
the project's coding, UI, validation, and review process.
