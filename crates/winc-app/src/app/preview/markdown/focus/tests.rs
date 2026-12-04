//! Markdown 专注模式分段的测试。

use super::*;

#[test]
fn focus_highlights_table_rows_individually_and_keeps_paragraphs_intact() {
    let sample = concat!(
        "第一段第一行\n",           // 0
        "包含 a | b 的第二行\n",    // 1
        "\n",                       // 2
        "| 项目 | 数值 | 说明 |\n", // 3
        "| --- | ---: | :--- |\n",  // 4
        "| 甲 | 10 | a \\| b |\n",  // 5
        "| 乙 | 20 | 正常内容 |\n", // 6
        "\n",                       // 7
        "列一 | 列二\n",            // 8
        "--- | ---\n",              // 9
        "值一 | 值二\n",            // 10
        "值三 | 值四\n",            // 11
        "\n",                       // 12
        "> | 引用表头 | 值 |\n",    // 13
        "> | --- | --- |\n",        // 14
        "> | 一 | 二 |\n",          // 15
        "\n",                       // 16
        "Setext | 标题\n",          // 17
        "---\n",                    // 18
        "\n",                       // 19
        "普通段落\n",               // 20
        "---\n",                    // 21
        "\n",                       // 22
        "$$\n",                     // 23
        "| A | B |\n",              // 24
        "| --- | --- |\n",          // 25
        "$$\n",                     // 26
    );
    let rope = ropey::Rope::from_str(sample);
    let cases = [
        (0, (0, 1)),
        (1, (0, 1)),
        (2, (2, 2)),
        (3, (3, 3)),
        (4, (4, 4)),
        (5, (5, 5)),
        (6, (6, 6)),
        (8, (8, 8)),
        (9, (9, 9)),
        (10, (10, 10)),
        (11, (11, 11)),
        (13, (13, 13)),
        (14, (14, 14)),
        (15, (15, 15)),
        (17, (17, 18)),
        (18, (17, 18)),
        (20, (20, 21)),
        (21, (20, 21)),
        (23, (23, 26)),
        (24, (23, 26)),
        (25, (23, 26)),
        (26, (23, 26)),
    ];
    for (line, range) in cases {
        let at = rope.line_to_char(line);
        assert_eq!(paragraph_lines(&rope, at), range, "第 {line} 行");
    }
}

#[test]
fn focus_keeps_adjacent_blocks_and_fenced_table_examples_separate() {
    let sample = concat!(
        "## 紧邻表头的标题\n",     // 0
        "| A | B |\n",             // 1
        "| --- | --- |\n",         // 2
        "| 1 | 2 |\n",             // 3
        "紧接表格的正文第一行\n",  // 4
        "紧接表格的正文第二行\n",  // 5
        "| C | D |\n",             // 6
        "| --- | --- |\n",         // 7
        "| 3 | 4 |\n",             // 8
        "- 带 | 的列表项\n",       // 9
        "\n",                      // 10
        "```markdown\n",           // 11
        "| 代码块内表头 | 值 |\n", // 12
        "| --- | --- |\n",         // 13
        "| 1 | 2 |\n",             // 14
        "```\n",                   // 15
        "\n",                      // 16
        "## 带 | 的标题\n",        // 17
        "| --- | --- |\n",         // 18
    );
    let rope = ropey::Rope::from_str(sample);
    let cases = [
        (0, (0, 0)),
        (1, (1, 1)),
        (2, (2, 2)),
        (3, (3, 3)),
        (4, (4, 5)),
        (5, (4, 5)),
        (6, (6, 6)),
        (7, (7, 7)),
        (8, (8, 8)),
        (9, (9, 9)),
        (11, (11, 15)),
        (12, (11, 15)),
        (13, (11, 15)),
        (14, (11, 15)),
        (15, (11, 15)),
        // ATX 标题不能作为表头，不拆成表格。
        (17, (17, 18)),
        (18, (17, 18)),
    ];
    for (line, range) in cases {
        let at = rope.line_to_char(line);
        assert_eq!(paragraph_lines(&rope, at), range, "第 {line} 行");
    }
}

#[test]
fn focus_keeps_row_level_highlighting_deep_inside_large_tables() {
    let mut sample = String::from("| Col1 | Col2 |\n| --- | --- |\n");
    for i in 0..(PARAGRAPH_LOOK + 40) {
        sample.push_str(&format!("| row-{i} | val-{i} |\n"));
    }
    let rope = ropey::Rope::from_str(&sample);
    for line in [0, 1, 2, PARAGRAPH_LOOK + 1, PARAGRAPH_LOOK + 25] {
        let at = rope.line_to_char(line);
        assert_eq!(paragraph_lines(&rope, at), (line, line), "第 {line} 行");
    }
}
