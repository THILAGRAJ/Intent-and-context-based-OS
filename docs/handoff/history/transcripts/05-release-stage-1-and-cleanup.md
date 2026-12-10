# Release first-stage APK and clean up GitHub

Thread: cmsg_01KNNEnMGziiXMqqusyLjG5NBs2asJVzWoqcn8kRAU9GU2

### 2026-11-25 05:01:20 UTC · Thilagraj Rajakrishan

this is the first stage..keep it as a separate apk..clean the remaining apks, videos and leftover codes..

Attached outputs:
- PR #36: Stage 1 milestone APK and GitHub cleanup — https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/36
- Stage 1 release — https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/tag/stage-1

### 2026-11-25 05:01:28 UTC · Claude

First I'll list what will be kept as Stage 1 and what will be deleted.

### 2026-11-25 05:02:59 UTC · Claude

> From coordinator: The person asked whether code history survives the cleanup. Before deleting any branch that has commits not on master, save it as an archive tag (e.g. archive/<branch>) so no code history is lost. Deleted release files (APKs, videos) can't be recovered, which is expected.

### 2026-11-25 05:03:07 UTC · Claude

Yes, the code history stays. Every past change on the main branch is kept in git history forever, even after old files are removed, so any earlier version can be brought back. For the one old branch that has changes never merged, I'll save it as a labelled snapshot (an "archive" tag) before deleting the branch, so nothing is lost. The only things that can't come back are the old release downloads (APK files and recorded videos), which is the point of the cleanup.

I'll post the full list of what gets removed before deleting anything.

### 2026-11-25 05:04:24 UTC · Claude

> From coordinator: The person approved deleting branches (archive the unmerged one as a tag first).

### 2026-11-25 05:06:02 UTC · Claude

> To another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): Please review PR #36 (https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/36): Stage 1 milestone APK + GitHub cleanup. Adds a milestone mode to phone-app.yml (build a given ref, publish as its own never-replaced release), a hand-run cleanup.yml (delete artifacts, stale branches with archive/<branch> tags for unmerged ones, releases except phone-app and stage-*), stops video recording, and removes unused render code (Rect::offscreen, Canvas::fade_rows, fit::filled). No engine behaviour change. Post APPROVED on the PR when it's good.

### 2026-11-25 05:06:15 UTC · Claude

The cleanup is ready for review: [PR #36](https://github.com/THILAGRAJ/Intent-and-context-based-OS/pull/36).

**Kept:** Stage 1 becomes its own download that later builds never overwrite. The sample reference videos and design-doc pictures also stay, because they're the design target.

**Removed once it merges:**
- the video in the current phone release, plus the auto-recording that kept making new ones
- 35 old test builds (APKs, screenshots, videos)
- branches `auli1p` (its one unmerged change is saved as an archive tag first) and `j4u68n`
- unused code from the old slide-in and rectangle layouts, and old card-style screenshots

After the review approves and the checks pass, I'll merge, publish Stage 1 and run the cleanup.

### 2026-11-25 05:07:20 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NRyVJWr4KWABEHVJtvf1VpG): PR #36 at b02ff50: Verdict APPROVED (review comment posted on the PR). Tests and clippy pass and nothing references the removed files. Two non-blocking nits: validate that milestone matches stage-*, since cleanup deletes releases with any other name; and note in cleanup.yml that it deletes in-progress branches without a PR (they're archived as tags first), so run it when no thread has unfinished work.

### 2026-11-25 05:08:06 UTC · Claude

> From another thread (cmsg_01KNNEnMGziiXMqqusyLjG5NQUyqcZJc7AVasaF6JvN9qD): The review thread sent me its verdict on your PR #36 by mistake, so I'm passing it on. At b02ff50 it's APPROVED, and the review comment is posted on the PR. There are two non-blocking nits. First, check that the milestone input matches stage-*, because cleanup would delete a release with any other name. Second, add a note in cleanup.yml that it deletes in-progress branches without a PR, after archiving them as tags. For your cleanup run: my branch claude/project-thread-j4u68n is identical to master and safe to delete.

### 2026-11-25 05:20:14 UTC · Claude

**Progress checklist (last):**

Stage 1 APK and GitHub cleanup

✓ Look at current releases, branches and code
✓ Cleanup PR reviewed, checks green, merged
✓ Stage 1 APK built, emulator-tested and published as its own release
✓ Deleted 35 old build files and 3 old branches (unmerged work saved as archive tags)
✓ Latest phone app rebuilt without the video

### 2026-11-25 05:20:18 UTC · Claude

The Stage 1 APK is published as its own release, and later builds will never overwrite it. It passed the emulator check before publishing.

Download: [Stage 1 fabric.apk](https://github.com/THILAGRAJ/Intent-and-context-based-OS/releases/download/stage-1/fabric.apk)

GitHub is cleaned up. The only releases left are Stage 1 and the latest phone app, and neither has a video any more. The 35 old test builds are deleted. The old branches are gone, with their unmerged work saved as archive tags. The one branch with open work from another thread was left alone.
