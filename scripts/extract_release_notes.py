#!/usr/bin/env python3
"""
Extract or auto-generate collector-friendly release notes for a given tag.

Resolution order:
1. If RELEASE_NOTES.md contains an explicit section for `<tag>`, extract it.
2. Otherwise, inspect Git history since the previous semantic version tag,
   fetch merged PR descriptions (when available), and extract the user-facing
   collector summary above Technical Details / <details>.
3. If neither yields release notes, exit 1 so callers can fall back to
   `gh release create --generate-notes`.

Usage:
    python3 scripts/extract_release_notes.py <tag> [output_file] [options]
"""

import argparse
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Dict, List, Optional, Tuple

SEMVER_RE = re.compile(r"^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
MERGE_PR_RE = re.compile(r"Merge pull request #(\d+)\b", re.IGNORECASE)
SQUASH_PR_RE = re.compile(r"\(#(\d+)\)\s*$")
RELEASE_COMMIT_RE = re.compile(r"^chore\(release\):", re.IGNORECASE)
CLOSES_LINE_RE = re.compile(
    r"^\s*(?:closes|fixes|resolves)\s+#\d+(?:\s*,\s*(?:closes|fixes|resolves)?\s*#\d+)*\s*$",
    re.IGNORECASE,
)
TECH_CUTOFF_RE = re.compile(
    r"^\s*(?:#{1,6}\s*(?:[^\w\s]+\s*)?technical details\b|<details\b|<!--\s*technical-details\s*-->)",
    re.IGNORECASE,
)
GENERIC_HEADING_RE = re.compile(
    r"^\s*#{1,4}\s*(?:[^\w\s]+\s*)?"
    r"(?:what'?s new for stamp collectors|summary for stamp collectors|"
    r"overview for stamp collectors|collector summary|summary|overview)\s*$",
    re.IGNORECASE,
)
CONVENTIONAL_PREFIX_RE = re.compile(
    r"^(?:feat|fix|docs|refactor|perf|style|test|build|ops|chore)"
    r"(?:\([^)]+\))?!?:\s*",
    re.IGNORECASE,
)
TRAILING_ISSUE_REF_RE = re.compile(
    r"\s*\((?:(?:fixes|closes|resolves)\s+)?#\d+(?:\s*,\s*#\d+)*\)\s*$",
    re.IGNORECASE,
)
HR_LINE_RE = re.compile(r"^\s*(?:---+|\*\*\*+|___+)\s*$")


def parse_semver(tag: str) -> Optional[Tuple[int, int, int]]:
    m = SEMVER_RE.match(tag.strip())
    if not m:
        return None
    return int(m.group(1)), int(m.group(2)), int(m.group(3))


def extract_from_release_notes_md(notes_path: Path, clean_tag: str) -> Optional[str]:
    if not notes_path.exists():
        return None
    text = notes_path.read_text(encoding="utf-8")
    pattern = (
        rf"^(#+\s+Stamp Album Generator\s+v?{re.escape(clean_tag)}\s+Release Notes\b"
        rf".*?)(?=\n#+\s+Stamp Album Generator\b|\Z)"
    )
    m = re.search(pattern, text, re.DOTALL | re.IGNORECASE | re.MULTILINE)
    if not m:
        return None
    lines = m.group(1).strip().splitlines()
    while lines and (not lines[-1].strip() or HR_LINE_RE.match(lines[-1])):
        lines.pop()
    content = "\n".join(lines).strip()
    non_heading_lines = [ln for ln in lines[1:] if ln.strip()]
    if len(content) > 50 and non_heading_lines:
        return content
    return None


def run_git(args: List[str], cwd: Optional[Path] = None) -> Optional[str]:
    try:
        res = subprocess.run(
            ["git", *args],
            cwd=str(cwd) if cwd else None,
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode != 0:
            return None
        return res.stdout
    except OSError:
        return None


def resolve_target_ref(raw_tag: str, cwd: Optional[Path] = None) -> str:
    for candidate in (
        f"refs/tags/{raw_tag}",
        f"refs/tags/v{raw_tag.lstrip('v')}",
        raw_tag,
    ):
        if (
            run_git(["rev-parse", "--verify", "--quiet", candidate], cwd=cwd)
            is not None
        ):
            return candidate
    return "HEAD"


def find_previous_semver_tag(
    clean_tag: str, target_ref: str, cwd: Optional[Path] = None
) -> Optional[str]:
    target_sv = parse_semver(clean_tag)
    if target_sv is None:
        return None
    raw_tags = run_git(["tag", "--list", "v[0-9]*"], cwd=cwd)
    if not raw_tags:
        return None

    older: List[Tuple[Tuple[int, int, int], str]] = []
    for line in raw_tags.splitlines():
        t = line.strip()
        sv = parse_semver(t)
        if sv is not None and sv < target_sv:
            older.append((sv, t))

    if not older:
        return None
    older.sort(reverse=True)

    # Prefer the highest older tag that is an ancestor of target_ref.
    for _, tag_name in older:
        if (
            run_git(["merge-base", "--is-ancestor", tag_name, target_ref], cwd=cwd)
            is not None
        ):
            return tag_name
    return older[0][1]


def discover_changes_in_range(
    prev_tag: Optional[str], target_ref: str, cwd: Optional[Path] = None
) -> Tuple[List[int], List[str]]:
    rev_range = f"{prev_tag}..{target_ref}" if prev_tag else target_ref
    log_args = ["log", "--first-parent", "--format=%H%x1f%s%x1e", rev_range]
    if not prev_tag:
        log_args.insert(2, "-n")
        log_args.insert(3, "25")
    out = run_git(log_args, cwd=cwd)
    if not out:
        return [], []

    pr_numbers: List[int] = []
    seen_prs = set()
    standalone_subjects: List[str] = []

    for record in out.split("\x1e"):
        record = record.strip()
        if not record:
            continue
        parts = record.split("\x1f", 1)
        if len(parts) < 2:
            continue
        subject = parts[1].strip()
        if not subject or RELEASE_COMMIT_RE.match(subject):
            continue

        m_merge = MERGE_PR_RE.search(subject)
        if m_merge:
            pr_num = int(m_merge.group(1))
            if pr_num not in seen_prs:
                seen_prs.add(pr_num)
                pr_numbers.append(pr_num)
            continue

        m_squash = SQUASH_PR_RE.search(subject)
        if m_squash:
            pr_num = int(m_squash.group(1))
            if pr_num not in seen_prs:
                seen_prs.add(pr_num)
                pr_numbers.append(pr_num)
            continue

        if subject.lower().startswith("merge branch ") or subject.lower().startswith(
            "merge remote-tracking"
        ):
            continue

        standalone_subjects.append(subject)

    return pr_numbers, standalone_subjects


def detect_repository(
    explicit_repo: Optional[str], cwd: Optional[Path] = None
) -> Optional[str]:
    if explicit_repo:
        return explicit_repo.strip()
    env_repo = os.environ.get("GITHUB_REPOSITORY", "").strip()
    if env_repo:
        return env_repo
    remote = run_git(["remote", "get-url", "origin"], cwd=cwd)
    if not remote:
        return None
    remote = remote.strip()
    m = re.search(r"github\.com[:/]([^/\s]+/[^/\s]+?)(?:\.git)?$", remote)
    return m.group(1) if m else None


def fetch_pr_info(
    pr_number: int,
    repo: Optional[str],
    pr_cache: Optional[Dict[int, dict]] = None,
) -> Optional[dict]:
    if pr_cache is not None:
        return pr_cache.get(pr_number)

    if not repo:
        return None

    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    api_url = os.environ.get("GITHUB_API_URL", "https://api.github.com").rstrip("/")

    if token:
        url = f"{api_url}/repos/{repo}/pulls/{pr_number}"
        req = urllib.request.Request(
            url,
            headers={
                "Accept": "application/vnd.github+json",
                "Authorization": f"Bearer {token}",
                "User-Agent": "StampAlbumGen2-ReleaseNotes",
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as exc:
            print(
                f"Warning: GitHub API lookup failed for PR #{pr_number}: {exc}",
                file=sys.stderr,
            )

    # Local fallback via gh CLI when available and authenticated.
    try:
        res = subprocess.run(
            [
                "gh",
                "pr",
                "view",
                str(pr_number),
                "--repo",
                repo,
                "--json",
                "number,title,body,url",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode == 0 and res.stdout.strip():
            return json.loads(res.stdout)
    except (OSError, json.JSONDecodeError):
        pass

    return None


def clean_pr_title(title: str) -> str:
    cleaned = title.strip()
    cleaned = CONVENTIONAL_PREFIX_RE.sub("", cleaned)
    cleaned = TRAILING_ISSUE_REF_RE.sub("", cleaned).strip()
    if cleaned and cleaned[0].islower():
        cleaned = cleaned[0].upper() + cleaned[1:]
    return cleaned or title.strip()


def extract_user_facing_summary(body: str) -> str:
    if not body:
        return ""
    lines = body.replace("\r\n", "\n").replace("\r", "\n").splitlines()

    # Drop leading issue-closing lines and blank lines.
    start = 0
    while start < len(lines):
        ln = lines[start].strip()
        if not ln or CLOSES_LINE_RE.match(ln):
            start += 1
            continue
        break

    kept: List[str] = []
    for ln in lines[start:]:
        if TECH_CUTOFF_RE.match(ln):
            break
        kept.append(ln)

    # Trim trailing blank lines and horizontal rules.
    while kept and (not kept[-1].strip() or HR_LINE_RE.match(kept[-1])):
        kept.pop()

    # Drop leading generic wrapper heading ("What's New for Stamp Collectors", etc.).
    while kept and not kept[0].strip():
        kept.pop(0)
    if kept and GENERIC_HEADING_RE.match(kept[0]):
        kept.pop(0)
        while kept and not kept[0].strip():
            kept.pop(0)

    # Normalize heading levels inside a PR section so they nest neatly under ###.
    normalized: List[str] = []
    in_code = False
    for ln in kept:
        stripped = ln.strip()
        if stripped.startswith("```"):
            in_code = not in_code
            normalized.append(ln)
            continue
        if not in_code:
            m_head = re.match(r"^(#{1,3})(\s+.*)$", ln)
            if m_head:
                normalized.append("####" + m_head.group(2))
                continue
        normalized.append(ln)

    return "\n".join(normalized).strip()


def build_notes_from_changes(
    clean_tag: str,
    pr_entries: List[Tuple[int, Optional[dict]]],
    standalone_subjects: List[str],
) -> Optional[str]:
    missing_prs = [pr_num for pr_num, info in pr_entries if info is None]
    if missing_prs:
        missing_str = ", ".join(f"#{n}" for n in missing_prs)
        print(
            f"Warning: metadata unavailable for PR(s) {missing_str}; "
            "falling back to GitHub --generate-notes.",
            file=sys.stderr,
        )
        return None

    sections: List[str] = []
    bullet_only_prs: List[str] = []

    for pr_num, info in pr_entries:
        assert info is not None
        raw_title = str(info.get("title") or "").strip()
        title = clean_pr_title(raw_title) if raw_title else f"Pull Request #{pr_num}"
        summary = extract_user_facing_summary(str(info.get("body") or ""))
        if summary:
            sections.append(f"### {title} (#{pr_num})\n\n{summary}")
        elif raw_title:
            bullet_only_prs.append(f"- **{title}** (#{pr_num})")
        else:
            print(
                f"Warning: PR #{pr_num} has no title or summary; "
                "falling back to GitHub --generate-notes.",
                file=sys.stderr,
            )
            return None

    extra_bullets: List[str] = list(bullet_only_prs)
    for subj in standalone_subjects:
        cleaned = clean_pr_title(subj)
        extra_bullets.append(f"- {cleaned}")

    if not sections and not extra_bullets:
        return None

    out_parts: List[str] = [
        f"# Stamp Album Generator v{clean_tag} Release Notes",
        "## 🌟 What's New for Stamp Collectors",
    ]
    out_parts.extend(sections)
    if extra_bullets:
        if sections:
            out_parts.append(
                "### Additional Improvements\n\n" + "\n".join(extra_bullets)
            )
        else:
            out_parts.append("\n".join(extra_bullets))

    return "\n\n".join(out_parts).strip()


def load_pr_cache(path: Path) -> Dict[int, dict]:
    raw = json.loads(path.read_text(encoding="utf-8"))
    cache: Dict[int, dict] = {}
    if isinstance(raw, dict):
        for k, v in raw.items():
            cache[int(k)] = v
    elif isinstance(raw, list):
        for item in raw:
            if isinstance(item, dict) and "number" in item:
                cache[int(item["number"])] = item
    return cache


def parse_args(argv: List[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Extract or auto-generate release notes for a StampAlbumGen2 tag."
    )
    parser.add_argument("tag", help="Release tag (e.g. v1.15.14 or 1.15.14)")
    parser.add_argument(
        "output_file",
        nargs="?",
        default="release_notes_body.md",
        help="Destination markdown file (or '-' for stdout)",
    )
    parser.add_argument(
        "--notes-file",
        default="RELEASE_NOTES.md",
        help="Path to RELEASE_NOTES.md (default: RELEASE_NOTES.md)",
    )
    parser.add_argument(
        "--prev-tag",
        default=None,
        help="Explicit previous tag for git range generation",
    )
    parser.add_argument(
        "--repo",
        default=None,
        help="GitHub repository in owner/name form",
    )
    parser.add_argument(
        "--pr-json",
        default=None,
        help="Optional JSON file mapping PR numbers to {number, title, body} (for offline/test use)",
    )
    parser.add_argument(
        "--no-git",
        action="store_true",
        help="Only check RELEASE_NOTES.md; do not auto-generate from git/PR history",
    )
    return parser.parse_args(argv)


def write_output(output_file: str, content: str) -> None:
    text = content.rstrip() + "\n"
    if output_file == "-":
        sys.stdout.write(text)
    else:
        Path(output_file).write_text(text, encoding="utf-8")


def main(argv: Optional[List[str]] = None) -> int:
    args = parse_args(argv if argv is not None else sys.argv[1:])
    raw_tag = args.tag.strip()
    clean_tag = raw_tag.lstrip("v")
    if not clean_tag:
        print("Error: empty tag", file=sys.stderr)
        return 1

    # 1. Prefer an explicit section in RELEASE_NOTES.md for this exact version.
    try:
        from_md = extract_from_release_notes_md(Path(args.notes_file), clean_tag)
        if from_md:
            write_output(args.output_file, from_md)
            if args.output_file != "-":
                print(
                    f"Extracted release notes for v{clean_tag} from {args.notes_file} to {args.output_file}"
                )
            return 0
    except Exception as exc:
        print(f"Warning: error reading {args.notes_file}: {exc}", file=sys.stderr)

    if args.no_git:
        return 1

    # 2. Auto-generate collector-friendly notes from PRs/commits since the previous release tag.
    try:
        target_ref = resolve_target_ref(raw_tag)
        prev_tag = args.prev_tag or find_previous_semver_tag(clean_tag, target_ref)
        pr_numbers, standalone_subjects = discover_changes_in_range(
            prev_tag, target_ref
        )
        pr_cache = load_pr_cache(Path(args.pr_json)) if args.pr_json else None
        repo = detect_repository(args.repo) if pr_cache is None else None
        pr_entries = [
            (num, fetch_pr_info(num, repo, pr_cache=pr_cache)) for num in pr_numbers
        ]
        generated = build_notes_from_changes(clean_tag, pr_entries, standalone_subjects)
        if generated:
            write_output(args.output_file, generated)
            if args.output_file != "-":
                print(
                    f"Generated collector release notes for v{clean_tag} "
                    f"(from {prev_tag or 'start'}..{target_ref}) to {args.output_file}"
                )
            return 0
    except Exception as exc:
        print(f"Error generating release notes: {exc}", file=sys.stderr)

    return 1


if __name__ == "__main__":
    sys.exit(main())
