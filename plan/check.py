#!/usr/bin/env python3
"""Checks the plan tree: links resolve, totals add up, stories have their
sections and a model, phase totals match plan/README.md."""
import os
import re
import sys

ROOT = sys.argv[1]
PLAN = os.path.join(ROOT, "plan")
errors = []

LINK = re.compile(r"\[([^\]]*)\]\(([^)]+)\)")
STORY_LINE = re.compile(r"^\* \[[ x]\] \[([^\]]+)\]\(([^)]+)\) — (\d+) pts?")
MILESTONE_LINE = re.compile(
    r"^\* \[[ x]\] \*\*Milestone (\d+) — [^*]+\*\* \(\[[^\]]+\]\(([^)]+)\)\) — (\d+) pts?"
)
TOTAL = re.compile(r"^Total: (\d+) pts")


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


# 1. Every link in every plan markdown file resolves.
for dirpath, _, files in os.walk(PLAN):
    for name in files:
        # Structural links: READMEs and milestone files. Story bodies hold
        # markdown examples (`[a](a.md)`) that are not links into the tree.
        if not name.endswith(".md") or (name != "README.md" and not name.startswith("milestone-") and name != "backlog.md"):
            continue
        path = os.path.join(dirpath, name)
        for m in LINK.finditer(read(path)):
            target = m.group(2).split("#")[0]
            if not target or target.startswith("http"):
                continue
            if not os.path.exists(os.path.join(dirpath, target)):
                errors.append(f"{path}: broken link {target}")

# 2. Milestone files: story totals; stories have sections and a model.
track_totals = {}  # track -> {milestone number: (stories, points)}
for track in sorted(os.listdir(PLAN)):
    tdir = os.path.join(PLAN, track)
    if not os.path.isdir(tdir):
        continue
    readme = os.path.join(tdir, "README.md")
    if not os.path.exists(readme):
        continue
    track_totals[track] = {}
    listed = 0
    for line in read(readme).splitlines():
        m = MILESTONE_LINE.match(line)
        if not m:
            continue
        num, mfile, pts = int(m.group(1)), m.group(2), int(m.group(3))
        mpath = os.path.join(tdir, mfile)
        if not os.path.exists(mpath):
            errors.append(f"{readme}: milestone file missing {mfile}")
            continue
        stories = 0
        story_pts = 0
        total = None
        for sl in read(mpath).splitlines():
            sm = STORY_LINE.match(sl)
            if sm:
                stories += 1
                story_pts += int(sm.group(3))
                spath = os.path.join(tdir, sm.group(2))
                if not os.path.exists(spath):
                    errors.append(f"{mpath}: story file missing {sm.group(2)}")
                    continue
                text = read(spath)
                for section in ("## Refinement", "## Acceptance criteria", "## Execution notes"):
                    if section not in text:
                        errors.append(f"{spath}: missing {section}")
                if not re.search(r"\*\*Model:\*\* (haiku|sonnet|opus)", text):
                    errors.append(f"{spath}: no model")
                if not re.search(r"^As ", text, re.M) or not re.search(r"^I want", text, re.M) or not re.search(r"^so that", text, re.M):
                    errors.append(f"{spath}: user story lines missing")
                for crit in re.findall(r"^- \[[ x]\] ", text, re.M):
                    pass
            tm = TOTAL.match(sl)
            if tm:
                total = int(tm.group(1))
        if total != story_pts:
            errors.append(f"{mpath}: Total {total} != sum of stories {story_pts}")
        if pts != story_pts:
            errors.append(f"{readme}: milestone {num} says {pts} pts, stories sum to {story_pts}")
        track_totals[track][num] = (stories, story_pts)
        listed += pts
    tm = re.search(r"^Total: (\d+) pts across (\d+) milestones", read(readme), re.M)
    if tm:
        if int(tm.group(1)) != listed:
            errors.append(f"{readme}: Total {tm.group(1)} != sum {listed}")
        if int(tm.group(2)) != len(track_totals[track]):
            errors.append(f"{readme}: says {tm.group(2)} milestones, lists {len(track_totals[track])}")
    else:
        errors.append(f"{readme}: no Total line")

# 3. Phase totals in plan/README.md.
readme = read(os.path.join(PLAN, "README.md"))
short = {"core": "core", "markdown": "markdown", "nav": "nav", "search": "search", "term": "term",
         "keys": "keys", "tui": "tui", "ext": "ext", "code": "code", "git": "git", "web": "web",
         "release": "release"}
phase_rows = re.findall(r"^\| (\d+) \| ([^|]+) \| [^|]+ \| (\d+) \| (\d+) \|$", readme, re.M)
phase_members = dict(re.findall(r"^\| (\d+) \| ([a-z0-9, ]+) \|$", readme, re.M))
grand_stories = grand_pts = 0
for phase, _, stories, pts in phase_rows:
    members = [m.strip() for m in phase_members.get(phase, "").split(",") if m.strip()]
    s = p = 0
    for member in members:
        track, num = member.rsplit(" ", 1)
        got = track_totals.get(track, {}).get(int(num))
        if got is None:
            errors.append(f"plan/README.md: phase {phase} names {member}, not found")
            continue
        s += got[0]
        p += got[1]
    if (s, p) != (int(stories), int(pts)):
        errors.append(f"plan/README.md: phase {phase} says {stories}/{pts}, milestones sum to {s}/{p}")
    grand_stories += s
    grand_pts += p
gm = re.search(r"\*\*Total\*\* \| \| \*\*(\d+)\*\* \| \*\*(\d+)\*\*", readme)
if gm and (int(gm.group(1)), int(gm.group(2))) != (grand_stories, grand_pts):
    errors.append(f"plan/README.md: grand total {gm.group(1)}/{gm.group(2)} != {grand_stories}/{grand_pts}")

# 4. Track lines in plan/README.md: "N milestones, P pts".
for track, nums in track_totals.items():
    m = re.search(rf"\]\({track}/README.md\)[^\n]*?(\d+) milestones? \(?[^)]*\)?,? ?(\d+) pts", readme, re.S)
    if not m:
        m = re.search(rf"\({track}/README.md\).*?(\d+) milestones.*?(\d+) pts", readme, re.S)
    if m:
        total_pts = sum(p for _, p in nums.values())
        if int(m.group(2)) != total_pts:
            errors.append(f"plan/README.md: track {track} says {m.group(2)} pts, milestones sum to {total_pts}")

# 5. Every milestone that is in some phase, and every milestone in a phase listed.
in_phases = {m.strip() for v in phase_members.values() for m in v.split(",") if m.strip()}
for track, nums in track_totals.items():
    for num in nums:
        if f"{track} {num}" not in in_phases:
            errors.append(f"{track} {num} is in no phase")

for e in errors:
    print(e)
print(f"{'FAIL' if errors else 'OK'}: {grand_stories} stories, {grand_pts} pts")
sys.exit(1 if errors else 0)
