# RustySync agent instructions

Continue the existing mobile LED controller and preserve the stack. Read
[README.md](README.md), [REVIEW.md](REVIEW.md), and the local `HANDOFF.md`
if present. Keep local handoffs out of Git.

## Skills (local, versioned with the repo)

- Use [Ponytail](.agents/skills/ponytail/SKILL.md) on all coding tasks: smallest
  complete fix, existing patterns and libraries first, preserve validation and
  error handling, test risky paths.
- For the user's requested line-by-line review, apply
  [Ponytail Audit](.agents/skills/ponytail-audit/SKILL.md) to the authored
  application and build/test code, and
  [Ponytail Review](.agents/skills/ponytail-review/SKILL.md) to changes. Review
  connected callers, not just diffs. Fix confirmed bugs, add targeted tests,
  and record results and unchecked areas in REVIEW.md. Third-party skill
  files, generated files and dependency source are not authored app code;
  distinguish their checks from the application review.
- Use [UI/UX Pro Max](.agents/skills/ui-ux-pro-max/SKILL.md) for UI decisions,
  accessibility, responsive layout and UX review. Read
  `design-system/rustysync/MASTER.md` and the relevant page file first.
  Follow their design direction; do not change the UI merely to fix packaging.
- Preserve vendored skill versions and licenses. See
  [.agents/skills/README.md](.agents/skills/README.md) for provenance.

## Immediate objective

Build an **unsigned ARM64 Android release APK** and an **unsigned ARM64
iPhone device IPA** locally on macOS. Verify them and place them under `dist/`.
Do not invoke GitHub Actions, use paid remote runners, sign packages, create
certificates, or upload keys/profiles. Ask before installing tools, changing
system settings, or running anything requiring administrator rights. Keep
signing secrets out of chat and Git.

Keep app identifier `com.huehaze.app`, Rust/Tauri 2, local/offline transport
architecture and both initial models (Govee H6176 and BanLanX SP668E). Confirm
the model and supported protocol before any hardware write. Discovery and
manual IP control must remain local; do not silently add cloud dependencies,
accounts or telemetry. Do not change LED firmware or unknown device settings.

## Finish and report

- Re-run the checks in the README. Run physical-device tests only with
  access and approval. Label simulated results as such and confirm light
  behavior on physical devices.
- Keep builds unsigned and validate package IDs, architectures, permissions and
  signatures. Show exact paths and any failures. Preserve the ability to stop a
  synchronized effect and keep UI accessibility checks.
- Check for local edits and fetch the active upstream before editing.
  Preserve other people's work and keep generated mobile projects,
  credentials, signing files and binaries out of Git. If
  pushing necessary source fixes for the local-build task, include
  `[skip ci]` in commit messages to avoid triggering billable push CI. Keep
  manual workflows available for a future explicitly authorized run.
- Update local handoff notes, if present, and REVIEW.md with completed checks.
  Report remaining issues, untested physical behavior and any scope decisions.
