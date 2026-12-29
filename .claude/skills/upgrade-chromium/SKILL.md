---
name: upgrade-chromium
description: Upgrade Fiber to a newer Chromium release, point or milestone. Covers choosing the version, syncing, rebasing patches/chromium/ and resolving its conflicts, fixing //fiber against Chromium's changes, reviewing the release's commits against an inventory of what Fiber hooks, verifying, and committing. Use when asked to upgrade, update, bump or rebase Chromium, or to move CHROMIUM_VERSION.
---

# Upgrading Chromium

Fiber builds on a Chromium Stable release for Mac, pinned in `CHROMIUM_VERSION`.
Read the tenets in `.agents/OVERVIEW.md` and `.agents/docs/chromium.md`
first: every resolution below keeps their rules.

- **Point releases** (155.0.8059.12 → 155.0.8059.26) are fixes on the same
  branch. The patches usually merge cleanly, though a fix can land beside a
  hook. Most of the time goes to the build.
- **Milestones** (155 → 156) come every four weeks, with a few conflicts,
  compile errors in `//fiber`, and new Chrome UI and features to hook or turn
  off.

`OLD` and `NEW` below are the two releases.

## 1. Choose the release

Take the newest on the Stable channel for Mac. Stable rolls out gradually, and
Fiber takes the newest release while it's still rolling out:

    curl -s 'https://versionhistory.googleapis.com/v1/chrome/platforms/mac/channels/stable/versions?pageSize=1'

Preview the rebase without changing the checkout (this fetches `NEW`):

    scripts/rebase_patches.sh --dry-run "$(cat CHROMIUM_VERSION)" NEW

## 2. Before syncing

- `git status` is clean, and running `make patches` leaves it clean, so
  `chromium/src` has no edits that aren't in a patch. If it doesn't, put
  `patches/` back with `git checkout -- patches/` and `git clean -f patches/`
  before going on: the rebase takes every file there as a patch, untracked ones
  too.
- For a milestone, run `make size` while `out/Release` is still built at `OLD`.
  The run after the upgrade then reports what moved since. Each run replaces
  `out/Release/size/` and prints only the 20 largest moves, so copy its `.tsv`
  files and `link.map` to the scratch directory for step 7. The relink fails
  when `out/Release` was built by CI (the link names the runner's paths) or
  against an Xcode SDK since replaced. The map is written before the failure;
  copy it, with the `.tsv` files the last successful run left.

## 3. Sync

    echo NEW > CHROMIUM_VERSION
    make sync

Don't commit `CHROMIUM_VERSION` on its own. `make sync` reads the release the
patches were made against from the committed one, so the new version goes in
the same commit as the rebased patches.

`make sync` prints `fetching <dependency>` for each dependency that moved, and
fetches only those commits, so a point release syncs in minutes. If gclient
reports `STALL DETECTED`, it has fallen back to fetching a repository's whole
history (see `scripts/sync_chromium.sh`): stop it and find out why.

When the patches don't apply to `NEW` as they are, `make sync` rebases them
with `scripts/rebase_patches.sh`. Each patched file becomes a three-way merge
of `OLD`, `NEW`, and `OLD` with its patch. When every file merges cleanly, the
script rewrites the patches. Otherwise it lists what needs you:

- **Conflicts:** the file has conflict markers. `NEW`'s lines come first,
  then `||||||| OLD`'s, then `=======` Fiber's, ending at `>>>>>>> Fiber`.
- **Deleted upstream, or moved and rewritten:** the script wrote nothing for
  these. The old patch in `patches/chromium/` is all you have.
- **Moved upstream:** the patch followed the file. `make patches` renames the
  patch.
- **Already upstream:** the file now reads as the patch had it, so its patch
  goes away.

Until `make patches` saves the rebase, `make build` and `make sync` refuse to
run. To start over, `scripts/rebase_patches.sh --abort` discards the rebase,
including your resolutions, and then `make sync` runs it again.

## 4. Resolve

For each file, see what upstream did (`git -C chromium/src diff OLD NEW --
<file>`), then apply the patch's intent to `NEW`'s code. Each patch keeps its
`// Fiber:` comment (`# Fiber:` in GN) and has no logic of its own. A patch
is one of three kinds:

- **A hook** calls into `fiber::`. Keep it where Chrome now makes the same
  decision. If the decision moved (a function was split, a factory was
  added), follow it.
- **A cut** removes a registration, source file or pak so the linker drops
  it. Keep it removed. If upstream added something next to it, decide whether
  the addition belongs to the surface Fiber cut. If it does, cut it too, under
  the same comment. If you can't tell, keep it and flag it in your summary.
- **A relaxation** loosens an assumption of Chrome's views code. Check that the
  assumption still exists.

If a file is gone, find where its code went (`git -C chromium/src grep
<symbol> NEW`) and make the edit there. If Chromium itself removed something a
cut took out, drop the cut.

The files under `third_party/ffmpeg/chromium/config/`, and
`ffmpeg_generated.gni`, are generated. Their patches add the ADTS demuxer and
the AAC parser (`.agents/docs/media.md`). If Chromium rolled ffmpeg, add those same
entries to the new files rather than merging them line by line. Files in the
nested repositories (ffmpeg, `third_party/devtools-frontend/src`) otherwise
resolve like any other.

Then run `make patches`, which refuses while conflict markers remain. Review
`git status patches/` and `git diff patches/`. You should be able to explain
every added or removed patch as a move or a dropped patch, and every patch you
resolved should read as you meant it.

## 5. Build

    make build
    make build OUT=Default

The first is what `make size` and `make install` use; the second has DCHECKs
on, for step 7, and catches what only breaks in a component build (a missing
export). A new release rebuilds nearly everything in each, which takes hours
for a milestone.

To see `//fiber`'s errors first, in minutes, compile just its sources, as
`../../fiber/<path>.cc^` (or `.mm^`) targets to `autoninja -C out/Release`,
after `scripts/apply_patches.sh` and the bindings step `build_chromium.sh`
runs first. zsh doesn't split an unquoted variable into words, so pass the
list of targets from bash. Never run a second build in an out directory while
one is running there. Fixes made while it runs need another `make build`
after: one that changes a signature can fail the first's link, as an undefined
symbol. After an Xcode update, the build first needs its Metal toolchain again
(`xcodebuild -downloadComponent MetalToolchain`).
Errors in `//fiber` come from changes to Chromium's API. Fix them the way
Chrome's own callers changed in the same release (`git -C chromium/src grep`).
A new pure virtual method in an interface Fiber implements (`BrowserWindow`,
`LocationBar`…) needs either a real implementation or one that fails safe:
it cancels or denies, and never falls back to views. Fix an error in a patched
Chromium file there, then run `make patches`.

If the user leaves the build to CI, skip this step and the checks in step 7
that need a build, and say which ones you skipped. Note that the local
`out/Release` and `out/Default` are then stale, and their next builds rebuild
most of Chromium. Without a build, `git -C chromium/src diff --stat OLD NEW --`
over the headers `core/` includes (step 6) shows whether `//fiber`'s API moved.

## 6. Review the release against what Fiber depends on

The rebase and the compiler only see the lines Fiber patches and the APIs it
calls. A release can also move a decision Fiber hooks to somewhere it doesn't,
or add something new of a kind Fiber replaces, cuts or turns off. Rather than
check a fixed list, take inventory of what Fiber depends on, then read the
release's commits against it.

**Take inventory** from the source, not from memory or a past upgrade: every
hunk in `patches/chromium/` (its `Fiber:` comment says why), `core/browser/`
(the Chrome interfaces it implements, the factories and observers it uses, and
`hooks/`, with its feature and pref overrides), and the docs
(`.agents/docs/chromium.md`, with what has no replacement, `interface.md`
and `media.md`). Write two lists to a scratch file:

- **Touch points:** each place in Chrome that Fiber hooks, cuts, relaxes or
  relies on, as a file and symbol, with what Fiber does there.
- **Kinds:** what the touch points have in common. These are the kinds of
  Chrome behavior Fiber intervenes in, put generally enough to recognize a new
  one: "views UI that a page, command or extension can open", "requests to
  Google the user didn't ask for", "decoding a patent-pool codec".

Split the reading among subagents working in parallel, each writing its part
to the scratch directory:
- the patches,
- `core/browser/` in two halves,
- `hooks/` with `media/`, `branding/` and the docs.

Subagents running during `make sync` read the patches from `git show HEAD:…`,
since the sync rewrites `patches/`.

This is the one time all of Fiber is read at once, so also report anything
that contradicts the docs or the tenets, even where it has nothing to do
with the release.

Write the touch points' files to a watch file, one per line, with the
Chromium headers `core/` includes:

    git grep -hoE '#include "[^"]+\.h"' -- core | sed 's/#include "//; s/"$//' | grep -v '^fiber/' | sort -u

**List the commits** between the releases that touch code Fiber builds, on Mac
or Linux, in batches by area:

    .claude/skills/upgrade-chromium/changes.py OLD NEW <dir> --watch <watch file>

A `*` marks a commit that touches a file Fiber patches or watches. A point
release is a single batch of a few hundred commits; a milestone is about a
dozen batches.

**Diff the defaults** too. A subject rarely shows a default flipping, and
`changes.py` can't see inside nested repositories, so compare the two tags
directly: every `BASE_FEATURE`'s default, each Blink feature's `status` in
`runtime_enabled_features.json5`, and GN defaults in `*.gni`, the nested
repositories' included. Fiber's builds aren't official, so a default keyed on
`!is_official_build` ships in Fiber though it never does in Chrome. A flag Fiber
relies on being off can also stop mattering when a sibling flag turns on the
same surface, as `IsContextualTasksUIEnabled()` does, so read what consumes it.

**Triage** each batch against the inventory and the tenets in `.agents/OVERVIEW.md`. For
a milestone, give each batch to its own subagent, in parallel, at most a dozen
at a time. Flag:

- any marked commit whose change could move or bypass a touch point, or change
  what Fiber relies on there;
- any commit that adds or turns on something of a kind in the inventory;
- anything else that would break a tenet or a rule in `.agents/docs/media.md`.

When a subject doesn't say enough, read the commit's message and diff:
`changes.py --show <hash> --watch <watch file>` shows only the hunks in watched
files, then names the commit's other files. A dozen subagents at once run into
Gitiles' rate limit (HTTP 429); what a file became is also in the checkout,
which has both tags (`git -C chromium/src diff OLD NEW -- <path>`). Each flag
gives the commit, what it changes, the touch point or kind it affects, and why.
`--show` needs the batch file's 12-character hash. The shell is zsh, where
`"$TAG:chrome/..."` is a modifier (write `"${TAG}:chrome/..."`), and macOS's grep
has no `\b` (use `-w`). Both fail quietly, as an empty result.

**Investigate** each flag in the new tree, and decide what it needs: a hook, a
cut, a feature or pref turned off, a fail-safe, or nothing. Make the change,
and keep the decision for the commit message (step 8). If a flag is of a kind
the docs don't describe yet, add it to `.agents/docs/chromium.md`.

## 7. Verify

- `make size`: what Fiber cut stays cut. `chrome/browser/ui/views` and the New
  Tab page's directories mustn't grow back. For media, check the decoders
  `.agents/docs/media.md` lists as dead-stripped. A flag being off doesn't keep code
  out: when a directory grows, list its live objects from
  `out/Release/size/link.map` and find what references them. Upstream's keyed
  service factories are a common way in, since each is registered at startup
  whether or not its feature is on.
- Launch `out/Default`'s app as described under The app in
  `.agents/TESTING.md`. It should open a window and load a page with no crash
  or DCHECK on stderr. Only this build has sequence checks, so only it shows
  Chrome's thread-bound code reaching what Fiber moved off the main thread
  (`hooks/crash_reporter.h`).
- Run the media tests (`tests/media/README.md`).

## 8. Commit

When step 7's checks pass, commit without waiting to be asked: one commit,
`chromium NEW`, with `CHROMIUM_VERSION`, `patches/`, `core/` and whatever
else the upgrade changed (docs, this skill, tests). In the message, record the
decisions from steps 4 and 6 that the diff doesn't make plain: what was newly
cut or turned off, and what was kept because you weren't sure. Don't push.

Then ask the user to try the parts you can't drive: tabs, the tab overlay and
pins, the omnibar, the command palette, the find bar, a JavaScript dialog, a
permission prompt, installing an extension and opening its popup, docked
DevTools, Incognito, the profile switcher, Chrome's pages (`fiber://settings`,
history, downloads, extensions), and anything step 6 turned up. What they find
goes in commits of its own.

The app's version picks up `NEW` on its own (`core/branding/version.gni`).
Bumping `core/branding/VERSION` and tagging a release are the user's decisions.
A push to `main` makes CI sync and rebuild `out/Release` from scratch, which
takes hours.

When an upgrade teaches you something this skill doesn't cover, add it here.
