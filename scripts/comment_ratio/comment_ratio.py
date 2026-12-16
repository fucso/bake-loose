#!/usr/bin/env python3
"""コードコメントの比率を計測する。

対象は backend（src・tests）と frontend（src）。
比率は「空行を除いた行数に対する、コメントだけの行の割合」。コードと同じ行にある行末コメントは数えない。
結果はディレクトリ別、テストコード・非テストコード別に出す。計測結果で終了コードは変わらない。

使い方:
  scripts/comment_ratio/comment_ratio.py                        # 表を標準出力に出す
  scripts/comment_ratio/comment_ratio.py --format json          # JSON を出す
  scripts/comment_ratio/comment_ratio.py --format markdown --base base.json
                                                  # base の JSON との増減を載せた Markdown を出す
  scripts/comment_ratio/comment_ratio.py --root <dir>           # <dir> を計測する（既定はリポジトリのルート）
"""

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

TARGETS = [
    ("backend", "backend/src", {".rs"}),
    ("backend", "backend/tests", {".rs"}),
    ("frontend", "frontend/src", {".ts", ".tsx"}),
]

GUIDE_RATIO = 5.0
MARKER = "<!-- comment-ratio -->"

TS_TEST_FILE = re.compile(r"\.(test|spec)\.tsx?$")


def scan_rust(text):
    """各行の (コードを含むか, コメントを含むか, 行頭のブレース深さ, 行末のブレース深さ) を返す。"""
    n = len(text)
    i = 0
    line_has_code = False
    line_has_comment = False
    depth = 0
    depth_at_start = 0
    block_depth = 0
    result = []

    def end_line():
        nonlocal line_has_code, line_has_comment, depth_at_start
        result.append((line_has_code, line_has_comment, depth_at_start, depth))
        line_has_code = False
        line_has_comment = False
        depth_at_start = depth

    while i < n:
        c = text[i]
        if c == "\n":
            if block_depth:
                line_has_comment = True
            end_line()
            i += 1
            continue
        if block_depth:
            line_has_comment = True
            if text.startswith("/*", i):
                block_depth += 1
                i += 2
            elif text.startswith("*/", i):
                block_depth -= 1
                i += 2
            else:
                i += 1
            continue
        if text.startswith("//", i):
            line_has_comment = True
            while i < n and text[i] != "\n":
                i += 1
            continue
        if text.startswith("/*", i):
            line_has_comment = True
            block_depth = 1
            i += 2
            continue
        if c in " \t\r":
            i += 1
            continue
        raw = re.compile(r'b?r(#*)"').match(text, i)
        if raw and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            terminator = '"' + raw.group(1)
            line_has_code = True
            i = raw.end()
            while i < n and not text.startswith(terminator, i):
                if text[i] == "\n":
                    end_line()
                    line_has_code = True
                i += 1
            i += len(terminator)
            continue
        line_has_code = True
        if c == '"':
            i += 1
            while i < n and text[i] != '"':
                if text[i] == "\\":
                    i += 1
                if i < n and text[i] == "\n":
                    end_line()
                    line_has_code = True
                i += 1
            i += 1
            continue
        if c == "'":
            char = re.compile(r"'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^\\'\n])'").match(text, i)
            i = char.end() if char else i + 1
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
        i += 1
    end_line()
    return result


def scan_ts(text, is_tsx):
    """各行の (コードを含むか, コメントを含むか) を返す。"""
    n = len(text)
    i = 0
    in_block = False
    line_code = []
    line_comment = False
    result = []

    def end_line():
        nonlocal line_code, line_comment
        code = "".join(line_code)
        if is_tsx and line_comment:
            code = code.replace("{", "").replace("}", "")
        result.append((bool(code), line_comment))
        line_code = []
        line_comment = False

    while i < n:
        c = text[i]
        if c == "\n":
            if in_block:
                line_comment = True
            end_line()
            i += 1
            continue
        if in_block:
            line_comment = True
            if text.startswith("*/", i):
                in_block = False
                i += 2
            else:
                i += 1
            continue
        if text.startswith("//", i):
            line_comment = True
            while i < n and text[i] != "\n":
                i += 1
            continue
        if text.startswith("/*", i):
            line_comment = True
            in_block = True
            i += 2
            continue
        if c in " \t\r":
            i += 1
            continue
        line_code.append(c)
        if c in "\"'`":
            quote = c
            i += 1
            while i < n and text[i] != quote:
                if text[i] == "\\":
                    i += 1
                elif text[i] == "\n":
                    if quote != "`":
                        break
                    end_line()
                    line_code.append(c)
                i += 1
            i += 1
            continue
        i += 1
    end_line()
    return result


def classify_rust(path, text):
    """行ごとに (is_comment, is_blank, is_test) を返す。`#[cfg(test)]` の付いた項目の中はテストコード。"""
    in_tests_dir = "tests" in path.parts[:-1] or path.name == "tests.rs"
    lines = text.split("\n")
    scanned = scan_rust(text)
    test_until = None
    pending = False
    rows = []
    for idx, raw in enumerate(lines):
        has_code, has_comment, depth_start, depth_end = scanned[idx]
        stripped = raw.strip()
        is_test = in_tests_dir
        if test_until is not None:
            is_test = True
            if depth_end <= test_until:
                test_until = None
        elif pending:
            is_test = True
            if has_code and not stripped.startswith("#["):
                pending = False
                if depth_end > depth_start:
                    test_until = depth_start
        elif stripped.startswith("#[cfg(test)]"):
            is_test = True
            pending = True
        rows.append((not has_code and has_comment, not stripped, is_test))
    return rows


def classify_ts(path, text):
    is_tsx = path.suffix == ".tsx"
    is_test = bool(TS_TEST_FILE.search(path.name)) or "__tests__" in path.parts
    lines = text.split("\n")
    scanned = scan_ts(text, is_tsx)
    return [
        (not code and comment, not lines[idx].strip(), is_test)
        for idx, (code, comment) in enumerate(scanned)
    ]


def measure_file(path):
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".rs":
        return classify_rust(path, text)
    return classify_ts(path, text)


def group_name(root, base_dir, file):
    rel = file.relative_to(root / base_dir)
    parts = rel.parts
    if len(parts) == 1:
        return f"{base_dir}/(直下)"
    return f"{base_dir}/{parts[0]}"


def measure(root):
    stats = defaultdict(lambda: {"code": 0, "comment": 0, "test_code": 0, "test_comment": 0})
    for _area, base_dir, exts in TARGETS:
        base = root / base_dir
        if not base.is_dir():
            continue
        for file in sorted(base.rglob("*")):
            if not file.is_file() or file.suffix not in exts:
                continue
            group = group_name(root, base_dir, file)
            for is_comment, is_blank, is_test in measure_file(file):
                if is_blank:
                    continue
                key = "test_" if is_test else ""
                stats[group][key + ("comment" if is_comment else "code")] += 1
    return {
        group: {
            "lines": s["code"] + s["comment"],
            "comments": s["comment"],
            "test_lines": s["test_code"] + s["test_comment"],
            "test_comments": s["test_comment"],
        }
        for group, s in sorted(stats.items())
    }


def total(stats, predicate=lambda group: True):
    t = {"lines": 0, "comments": 0, "test_lines": 0, "test_comments": 0}
    for group, s in stats.items():
        if predicate(group):
            for k in t:
                t[k] += s[k]
    return t


def ratio(comments, lines):
    return 100.0 * comments / lines if lines else None


def fmt_ratio(comments, lines):
    r = ratio(comments, lines)
    return "-" if r is None else f"{r:.1f}%"


def fmt_cell(s, prefix):
    lines, comments = s[prefix + "lines"], s[prefix + "comments"]
    return f"{fmt_ratio(comments, lines)} ({comments}/{lines})"


def fmt_delta(current, base, prefix):
    if base is None:
        return "新規"
    r1 = ratio(current[prefix + "comments"], current[prefix + "lines"])
    r0 = ratio(base[prefix + "comments"], base[prefix + "lines"])
    if r1 is None or r0 is None:
        return "-"
    diff = r1 - r0
    if abs(diff) < 0.05:
        return "±0.0pt"
    return f"{diff:+.1f}pt"


def mark(current, prefix):
    r = ratio(current[prefix + "comments"], current[prefix + "lines"])
    return " ⚠️" if r is not None and r >= GUIDE_RATIO else ""


def build_rows(stats, base_stats):
    rows = []
    for area in ("backend", "frontend"):
        area_stats = {g: s for g, s in stats.items() if g.startswith(area + "/")}
        if not area_stats:
            continue
        for group, s in area_stats.items():
            base = base_stats.get(group) if base_stats is not None else None
            rows.append((group, s, base))
        area_total = total(stats, lambda g, a=area: g.startswith(a + "/"))
        base_total = (
            total(base_stats, lambda g, a=area: g.startswith(a + "/")) if base_stats is not None else None
        )
        rows.append((f"**{area} 合計**", area_total, base_total))
    rows.append(("**全体**", total(stats), total(base_stats) if base_stats is not None else None))
    return rows


def render_markdown(stats, base_stats):
    with_base = base_stats is not None
    header = ["ディレクトリ", "非テスト", "テスト"]
    if with_base:
        header = ["ディレクトリ", "非テスト", "増減", "テスト", "増減"]
    out = [MARKER, "## コメント比率", ""]
    out.append(
        f"空行を除いた行数に対する、コメントだけの行の割合。目安は {GUIDE_RATIO:.0f}% 未満（{GUIDE_RATIO:.0f}% 以上に ⚠️）。"
        "この数値で CI は失敗しない。"
    )
    out.append("")
    out.append("| " + " | ".join(header) + " |")
    out.append("|" + "|".join(["---"] + ["---:"] * (len(header) - 1)) + "|")
    for name, s, base in build_rows(stats, base_stats):
        cells = [name, fmt_cell(s, "") + mark(s, "")]
        if with_base:
            cells.append(fmt_delta(s, base, ""))
        cells.append(fmt_cell(s, "test_") + mark(s, "test_"))
        if with_base:
            cells.append(fmt_delta(s, base, "test_"))
        out.append("| " + " | ".join(cells) + " |")
    out.append("")
    out.append(
        "計測は `scripts/comment_ratio/comment_ratio.py`。"
        + ("増減は base ブランチとの差（pt）。" if with_base else "base との比較は取得できなかった。")
    )
    return "\n".join(out) + "\n"


def render_text(stats):
    plain = []
    for name, s, _ in build_rows(stats, None):
        plain.append((name.replace("**", ""), fmt_cell(s, ""), fmt_cell(s, "test_")))
    header = ("directory", "non-test", "test")
    widths = [max(len(r[i]) for r in plain + [header]) for i in range(3)]
    lines = ["  ".join(h.ljust(w) for h, w in zip(header, widths))]
    for row in plain:
        lines.append("  ".join(c.ljust(w) for c, w in zip(row, widths)))
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description="コードコメントの比率を計測する")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent.parent)
    parser.add_argument("--format", choices=["text", "markdown", "json"], default="text")
    parser.add_argument("--base", type=Path, help="base の計測結果（--format json の出力）")
    args = parser.parse_args()

    stats = measure(args.root)
    base_stats = None
    if args.base is not None:
        try:
            base_stats = json.loads(args.base.read_text(encoding="utf-8"))
        except (OSError, ValueError) as e:
            print(f"base の計測結果を読めなかった: {e}", file=sys.stderr)

    if args.format == "json":
        json.dump(stats, sys.stdout, ensure_ascii=False, indent=2)
        sys.stdout.write("\n")
    elif args.format == "markdown":
        sys.stdout.write(render_markdown(stats, base_stats))
    else:
        sys.stdout.write(render_text(stats))


if __name__ == "__main__":
    main()
