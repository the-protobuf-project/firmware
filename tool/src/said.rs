//! What a vendor program said when it failed, cut to the part that helps a person:
//! esptool prints a line for every block it moves, and the reason stands at the end.

/// How many lines of one stream an error shows.
const LINES: usize = 20;

/// True for a line that only counts: it has a percentage, such as `(35 %)` or `35.0%`.
fn counts(line: &str) -> bool {
    line.match_indices('%')
        .any(|(i, _)| line[..i].trim_end().ends_with(|c: char| c.is_ascii_digit()))
}

/// The end of a text: of lines that count, one after the other, only the last; then at most the last lines, with a note of how many are left out.
pub fn end(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let all = text.split(['\n', '\r']).map(str::trim_end);
    for l in all.filter(|l| !l.is_empty()) {
        if counts(l) && lines.last().is_some_and(|b| counts(b)) {
            lines.pop();
        }
        lines.push(l);
    }
    let cut = lines.len().saturating_sub(LINES);
    let kept = lines[cut..].join("\n");
    if cut == 0 {
        kept
    } else {
        format!("({cut} lines before this are left out)\n{kept}")
    }
}

/// The reason in one line: the last line that says error, else the last one with a word in it.
pub fn reason(text: &str) -> &str {
    let has = |l: &&str| l.chars().any(char::is_alphanumeric);
    let last = |f: &dyn Fn(&&str) -> bool| text.lines().map(str::trim).filter(has).rfind(f);
    last(&|l| l.to_ascii_lowercase().contains("error"))
        .or(last(&|_| true))
        .unwrap_or_default()
}
