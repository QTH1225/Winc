//! Markdown 源代码的专注模式：找出光标所在的段落，或表格中的当前行。

use winc_preview::markdown::cells;

use crate::app::preview::{PARAGRAPH_LOOK, line_text};

/// 光标 `at`（字符位置）所在的段落：前后到空行为止的首行和末行，各方向最多看
/// [`PARAGRAPH_LOOK`] 行。
///
/// GFM 表格（含表头、分隔行和数据行，以及引用块中的表格）按行聚焦，只保留光标所在的逻辑行，
/// 避免整张表格同时高亮；围栏代码块和公式块中的表格示例保持整块聚焦。
pub(crate) fn paragraph_lines(rope: &ropey::Rope, at: usize) -> (usize, usize) {
    let line = rope.char_to_line(at.min(rope.len_chars()));
    let blank = |l: usize| line_text(rope, l).trim().is_empty();
    if blank(line) {
        return (line, line);
    }
    let lines = rope.len_lines();
    let up_cap = line.saturating_sub(PARAGRAPH_LOOK);
    let first = (up_cap..line)
        .rev()
        .find(|&l| blank(l))
        .map_or(up_cap, |l| l + 1);
    let hit_cap = first == up_cap && first > 0;

    let mut open = None;
    let mut table_depth = None;
    let mut prev_header = None;
    let mut prev_outer_piped = None;
    let mut content_start = first;
    let mut line_in_fence = false;
    let mut line_depth = 0;
    let mut line_outer_piped = false;

    for l in first..=line {
        let text = line_text(rope, l);
        let (depth, rest) = strip_quote(&text);
        let in_fence = step_fence(&mut open, depth, rest);
        let outer_piped = !in_fence && is_outer_piped_row(rest);
        if l == line {
            line_in_fence = in_fence;
            line_depth = depth;
            line_outer_piped = outer_piped;
        }
        if in_fence {
            table_depth = None;
            prev_header = None;
        } else if table_depth == Some(depth) && is_table_row(rest) {
            content_start = l + 1;
            prev_header = None;
        } else if prev_header == Some(depth) && is_table_delimiter(rest) {
            table_depth = Some(depth);
            content_start = l + 1;
            prev_header = None;
        } else {
            table_depth = None;
            prev_header = is_table_row(rest).then_some(depth);
        }
        if l < line {
            prev_outer_piped = outer_piped.then_some(depth);
        }
    }

    if table_depth.is_some() {
        return (line, line);
    }
    // 光标位于表头行时，紧随其后的非空行是同层分隔行即构成表格。
    if prev_header == Some(line_depth) && line + 1 < lines {
        let next = line_text(rope, line + 1);
        if !next.trim().is_empty() {
            let (next_depth, next_rest) = strip_quote(&next);
            if next_depth == line_depth && is_table_delimiter(next_rest) {
                return (line, line);
            }
        }
    }
    // 超长表格（超过 `PARAGRAPH_LOOK` 行）看不到上方分隔行时，按首尾带 `|` 的连续行按行聚焦。
    if hit_cap && !line_in_fence && line_outer_piped && prev_outer_piped == Some(line_depth) {
        return (line, line);
    }

    // 光标不在表格内：向前避开紧邻的表格，向后扫描到空行或紧邻的下一张表格之前。
    let mut last = line;
    let mut next_header = None;
    let end = (lines - 1).min(line + PARAGRAPH_LOOK);
    for l in (line + 1)..=end {
        let text = line_text(rope, l);
        if text.trim().is_empty() {
            break;
        }
        let (depth, rest) = strip_quote(&text);
        let in_fence = step_fence(&mut open, depth, rest);
        if !in_fence && next_header == Some(depth) && is_table_delimiter(rest) {
            last = l - 2;
            break;
        }
        next_header = (!in_fence && is_table_row(rest)).then_some(depth);
        last = l;
    }

    (content_start, last)
}

/// 去掉行首的引用标记 `>`（每层前最多 3 个空格，后可带 1 个空白），返回引用层数与剩余文字。
fn strip_quote(line: &str) -> (usize, &str) {
    let bytes = line.as_bytes();
    let (mut at, mut depth) = (0, 0);
    loop {
        let spaces = bytes[at..].iter().take_while(|&&b| b == b' ').count();
        if spaces > 3 || bytes.get(at + spaces) != Some(&b'>') {
            break;
        }
        at += spaces + 1;
        if matches!(bytes.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        depth += 1;
    }
    (depth, &line[at..])
}

/// 推进围栏代码块（```` ``` ````、`~~~`）和公式块（`$$`）状态，返回当前行是否位于围栏内
/// （含起止围栏行）。
fn step_fence(open: &mut Option<(usize, u8, usize)>, depth: usize, rest: &str) -> bool {
    if let Some((quote, marker, len)) = *open {
        if depth < quote {
            *open = None;
        } else {
            if depth == quote && closes_fence(rest, marker, len) {
                *open = None;
            }
            return true;
        }
    }
    if let Some((marker, len)) = opens_fence(rest) {
        *open = Some((depth, marker, len));
        return true;
    }
    false
}

/// 是否为开围栏行（行首最多 3 个空格），返回围栏符号与长度。
fn opens_fence(rest: &str) -> Option<(u8, usize)> {
    let body = rest.trim_start_matches(' ');
    if rest.len() - body.len() > 3 {
        return None;
    }
    if body.trim_end() == "$$" {
        return Some((b'$', 2));
    }
    let &marker = body.as_bytes().first()?;
    if !matches!(marker, b'`' | b'~') {
        return None;
    }
    let len = body.bytes().take_while(|&b| b == marker).count();
    if len < 3 || (marker == b'`' && body[len..].contains('`')) {
        return None;
    }
    Some((marker, len))
}

/// 是否为与 `(marker, len)` 匹配的闭围栏行。
fn closes_fence(rest: &str, marker: u8, len: usize) -> bool {
    let body = rest.trim_start_matches(' ');
    if rest.len() - body.len() > 3 {
        return false;
    }
    if marker == b'$' {
        return body.trim_end() == "$$";
    }
    if body.as_bytes().first() != Some(&marker) {
        return false;
    }
    let run = body.bytes().take_while(|&b| b == marker).count();
    run >= len && body[run..].trim().is_empty()
}

/// 是否包含未转义的竖线 `|`。
fn has_unescaped_pipe(line: &str) -> bool {
    let mut escaped = false;
    for c in line.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '|' => return true,
            _ => {}
        }
    }
    false
}

/// 是否为会打断表格的块级起始标记（ATX 标题、无序/有序列表项或围栏起始行）。
fn is_block_interrupt(rest: &str) -> bool {
    let body = rest.trim_start_matches(' ');
    if rest.len() - body.len() > 3 {
        return false;
    }
    let bytes = body.as_bytes();
    let hashes = bytes.iter().take_while(|&&b| b == b'#').count();
    if (1..=6).contains(&hashes) && matches!(bytes.get(hashes), None | Some(b' ' | b'\t')) {
        return true;
    }
    if matches!(bytes.first(), Some(b'-' | b'*' | b'+'))
        && matches!(bytes.get(1), Some(b' ' | b'\t'))
    {
        return true;
    }
    let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if (1..=9).contains(&digits)
        && matches!(bytes.get(digits), Some(b'.' | b')'))
        && matches!(bytes.get(digits + 1), Some(b' ' | b'\t'))
    {
        return true;
    }
    opens_fence(rest).is_some()
}

/// 是否为 GFM 表格分隔行（必须包含未转义的 `|`，避免把 `---` 分隔线或 Setext 标题误判为表格）。
fn is_table_delimiter(rest: &str) -> bool {
    has_unescaped_pipe(rest) && cells::is_delimiter(rest)
}

/// 是否为 GFM 表格的表头或数据行。
fn is_table_row(rest: &str) -> bool {
    has_unescaped_pipe(rest) && !is_block_interrupt(rest)
}

/// 是否为首尾均带未转义 `|` 的表格行（用于超过 [`PARAGRAPH_LOOK`] 行的超长表格）。
fn is_outer_piped_row(rest: &str) -> bool {
    if is_block_interrupt(rest) {
        return false;
    }
    let trimmed = rest.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('|') || !trimmed.ends_with('|') {
        return false;
    }
    let before_last = &trimmed[..trimmed.len() - 1];
    let slashes = before_last.len() - before_last.trim_end_matches('\\').len();
    slashes.is_multiple_of(2)
}

#[cfg(test)]
mod tests;
