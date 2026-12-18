"""comment_ratio.py のテスト。fixtures/ の行数は手で数えた値。

実行: python3 -m unittest discover -s scripts/comment_ratio -v
"""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import comment_ratio as cr  # noqa: E402

FIXTURES = HERE / "fixtures"
SCRIPT = HERE / "comment_ratio.py"

EXPECTED = {
    "backend/src/(直下)": (2, 1, 2, 0),
    "backend/src/domain": (23, 7, 9, 1),
    "backend/tests/(直下)": (0, 0, 5, 1),
    "backend/tests/graphql": (0, 0, 2, 1),
    "frontend/src/(直下)": (2, 1, 0, 0),
    "frontend/src/components": (17, 7, 3, 2),
    "frontend/src/lib": (5, 3, 0, 0),
}


def stat(lines, comments, test_lines, test_comments):
    return {"lines": lines, "comments": comments, "test_lines": test_lines, "test_comments": test_comments}


def count(path):
    """ファイルの (非テスト行数, 非テストのコメント行数, テスト行数, テストのコメント行数)。"""
    rows = [r for r in cr.measure_file(path) if not r[1]]
    non_test = [r for r in rows if not r[2]]
    test = [r for r in rows if r[2]]
    return (
        len(non_test),
        sum(1 for r in non_test if r[0]),
        len(test),
        sum(1 for r in test if r[0]),
    )


class MeasureFixtures(unittest.TestCase):
    def test_groups_by_first_level_directory(self):
        stats = cr.measure(FIXTURES)
        self.assertEqual(
            {k: (v["lines"], v["comments"], v["test_lines"], v["test_comments"]) for k, v in stats.items()},
            EXPECTED,
        )

    def test_missing_target_directories_are_skipped(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(cr.measure(Path(d)), {})


class RustFile(unittest.TestCase):
    def test_comment_syntaxes_and_cfg_test_region(self):
        self.assertEqual(count(FIXTURES / "backend/src/domain/model.rs"), (23, 7, 9, 1))

    def test_trailing_comment_counts_in_both_lines_and_comments(self):
        rows = cr.measure_file(FIXTURES / "backend/src/domain/model.rs")
        is_comment, is_blank, _ = rows[6]
        self.assertTrue(is_comment, "`name: &'a str, // trailing`")
        self.assertFalse(is_blank, "行数にも数える")

    def test_comment_markers_inside_strings_are_not_comments(self):
        rows = cr.measure_file(FIXTURES / "backend/src/domain/model.rs")
        url_line = 12
        raw_lines = range(16, 20)
        self.assertFalse(rows[url_line][0])
        for i in raw_lines:
            self.assertFalse(rows[i][0], f"raw 文字列の中（{i + 1} 行目）")

    def test_external_test_module_declaration_does_not_swallow_following_code(self):
        self.assertEqual(count(FIXTURES / "backend/src/lib.rs"), (2, 1, 2, 0))

    def test_files_under_tests_dir_are_all_test(self):
        self.assertEqual(count(FIXTURES / "backend/tests/api.rs"), (0, 0, 5, 1))

    def test_trailing_comment_inside_cfg_test_counts_as_test_comment(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "x.rs"
            p.write_text("#[cfg(test)]\nmod t {\n    fn a() {} // c\n}\n")
            self.assertEqual(count(p), (0, 0, 4, 1))

    def test_attribute_between_cfg_test_and_item(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "x.rs"
            p.write_text("#[cfg(test)]\n#[allow(dead_code)]\nmod t {\n    // c\n}\nfn a() {}\n")
            self.assertEqual(count(p), (1, 0, 5, 1))


class TypeScriptFile(unittest.TestCase):
    def test_tsx_comments(self):
        self.assertEqual(count(FIXTURES / "frontend/src/components/Card.tsx"), (17, 7, 0, 0))

    def test_jsx_comment_line_is_comment(self):
        rows = cr.measure_file(FIXTURES / "frontend/src/components/Card.tsx")
        self.assertTrue(rows[11][0], "`{/* jsx comment */}`")
        self.assertTrue(rows[13][0], "複数行 JSX コメントの1行目")
        self.assertTrue(rows[14][0], "複数行 JSX コメントの最終行（`*/}`）")

    def test_template_literal_contents_are_code(self):
        rows = cr.measure_file(FIXTURES / "frontend/src/components/Card.tsx")
        self.assertFalse(rows[4][0])

    def test_test_file_is_test(self):
        self.assertEqual(count(FIXTURES / "frontend/src/components/Card.test.tsx"), (0, 0, 3, 2))

    def test_escaped_quote_leading_block_and_trailing_comment(self):
        self.assertEqual(count(FIXTURES / "frontend/src/lib/util.ts"), (5, 3, 0, 0))

    def test_trailing_comment_lines(self):
        rows = cr.measure_file(FIXTURES / "frontend/src/lib/util.ts")
        self.assertFalse(rows[2][0], "`'it\\'s // x'` は文字列")
        self.assertTrue(rows[3][0], "`/* leading block */ export ...`")
        self.assertTrue(rows[4][0], "`export const c = 3; // trailing`")


class Formatting(unittest.TestCase):
    def test_ratio(self):
        self.assertEqual(cr.fmt_ratio(1, 4), "25.0%")
        self.assertEqual(cr.fmt_ratio(0, 0), "-")

    def test_delta(self):
        cur = stat(10, 2, 0, 0)
        self.assertEqual(cr.fmt_delta(cur, stat(10, 1, 0, 0), ""), "+10.0pt")
        self.assertEqual(cr.fmt_delta(cur, stat(10, 3, 0, 0), ""), "-10.0pt")
        self.assertEqual(cr.fmt_delta(cur, stat(20, 4, 0, 0), ""), "±0.0pt")
        self.assertEqual(cr.fmt_delta(cur, None, ""), "新規")
        self.assertEqual(cr.fmt_delta(cur, stat(0, 0, 0, 0), ""), "-")

    def test_warning_mark_at_five_percent_or_more(self):
        self.assertEqual(cr.mark(stat(100, 5, 0, 0), ""), " ⚠️")
        self.assertEqual(cr.mark(stat(100, 4, 0, 0), ""), "")
        self.assertEqual(cr.mark(stat(0, 0, 0, 0), ""), "")

    def test_totals_are_summed_per_area(self):
        rows = {name: s for name, s, _ in cr.build_rows(cr.measure(FIXTURES), None)}
        self.assertEqual(rows["**backend 合計**"], stat(25, 8, 18, 3))
        self.assertEqual(rows["**frontend 合計**"], stat(24, 11, 3, 2))
        self.assertEqual(rows["**全体**"], stat(49, 19, 21, 5))

    def test_markdown_without_base(self):
        md = cr.render_markdown(cr.measure(FIXTURES), None)
        self.assertTrue(md.startswith(cr.MARKER))
        self.assertIn("| backend/src/domain | 30.4% (7/23) ⚠️ | 11.1% (1/9) ⚠️ |", md)
        self.assertIn("base との比較は取得できなかった", md)

    def test_markdown_with_base_shows_delta_and_new(self):
        stats = cr.measure(FIXTURES)
        base = json.loads(json.dumps(stats))
        base["backend/src/domain"]["comments"] = 5
        del base["frontend/src/lib"]
        md = cr.render_markdown(stats, base)
        self.assertIn("| backend/src/domain | 30.4% (7/23) ⚠️ | +8.7pt |", md)
        self.assertIn("| frontend/src/lib | 60.0% (3/5) ⚠️ | 新規 |", md)

    def test_text_output_lists_every_group(self):
        text = cr.render_text(cr.measure(FIXTURES))
        for group in EXPECTED:
            self.assertIn(group, text)


class Cli(unittest.TestCase):
    def run_cli(self, *args):
        return subprocess.run(
            [sys.executable, str(SCRIPT), "--root", str(FIXTURES), *args],
            capture_output=True,
            text=True,
        )

    def test_exits_zero_even_when_ratio_exceeds_guide(self):
        for fmt in ("text", "markdown", "json"):
            r = self.run_cli("--format", fmt)
            self.assertEqual(r.returncode, 0, r.stderr)

    def test_json_output_round_trips_into_base(self):
        base = self.run_cli("--format", "json").stdout
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "base.json"
            p.write_text(base)
            md = self.run_cli("--format", "markdown", "--base", str(p)).stdout
        self.assertIn("±0.0pt", md)
        self.assertNotIn("新規", md)

    def test_unreadable_base_is_reported_but_not_fatal(self):
        r = self.run_cli("--format", "markdown", "--base", "/nonexistent/base.json")
        self.assertEqual(r.returncode, 0)
        self.assertIn("base の計測結果を読めなかった", r.stderr)
        self.assertIn("base との比較は取得できなかった", r.stdout)


if __name__ == "__main__":
    unittest.main()
