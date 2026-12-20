//! A small RFC 4180 reader for the export files the importers read: comma separated, fields in
//! double quotes, `""` for a quote inside one, and line breaks allowed inside quotes. A leading
//! byte order mark is dropped. Rows may differ in length; blank lines between rows are skipped.

/// Parses `text` into rows of fields.
pub fn parse(text: &str) -> Result<Vec<Vec<String>>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    // True once the current row has any content, so a blank line is not a row of one empty field.
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if field.is_empty() => {
                started = true;
                loop {
                    match chars.next() {
                        Some('"') if chars.peek() == Some(&'"') => {
                            chars.next();
                            field.push('"');
                        }
                        Some('"') => break,
                        Some(ch) => field.push(ch),
                        None => {
                            return Err(format!(
                                "a quoted field is not closed (row {})",
                                rows.len() + 1
                            ));
                        }
                    }
                }
                match chars.peek() {
                    None | Some(',') | Some('\n') | Some('\r') => {}
                    Some(_) => {
                        return Err(format!(
                            "text after a closing quote (row {})",
                            rows.len() + 1
                        ));
                    }
                }
            }
            ',' => {
                started = true;
                row.push(std::mem::take(&mut field));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                end_row(&mut rows, &mut row, &mut field, &mut started);
            }
            '\n' => end_row(&mut rows, &mut row, &mut field, &mut started),
            ch => {
                started = true;
                field.push(ch);
            }
        }
    }
    end_row(&mut rows, &mut row, &mut field, &mut started);
    Ok(rows)
}

fn end_row(
    rows: &mut Vec<Vec<String>>,
    row: &mut Vec<String>,
    field: &mut String,
    started: &mut bool,
) {
    if *started {
        row.push(std::mem::take(field));
        rows.push(std::mem::take(row));
    }
    *started = false;
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn p(s: &str) -> Vec<Vec<String>> {
        parse(s).unwrap()
    }

    #[test]
    fn plain_rows_and_empty_fields() {
        assert_eq!(p("a,b,c\n1,,3\n"), [["a", "b", "c"], ["1", "", "3"]]);
        assert_eq!(p("a,b\n,\n"), [["a", "b"], ["", ""]]);
        assert_eq!(p("single"), [["single"]]);
        assert_eq!(p(""), Vec::<Vec<String>>::new());
    }

    #[test]
    fn quoted_fields_with_commas_quotes_and_newlines() {
        assert_eq!(
            p("\"a,b\",\"say \"\"hi\"\"\",\"two\nlines\"\n"),
            [["a,b", "say \"hi\"", "two\nlines"]]
        );
        assert_eq!(p("\"\",x\n"), [["", "x"]]);
        assert_eq!(p("x,\"\"\n"), [["x", ""]]);
    }

    #[test]
    fn crlf_blank_lines_bom_and_missing_final_newline() {
        assert_eq!(p("\u{feff}a,b\r\n\r\n1,2"), [["a", "b"], ["1", "2"]]);
        assert_eq!(p("a\r\n\"x\r\ny\"\r\n"), [["a"], ["x\r\ny"]]);
        assert_eq!(p("a,b\n\n\n1,2\n"), [["a", "b"], ["1", "2"]]);
    }

    #[test]
    fn a_quote_in_the_middle_of_a_field_is_text() {
        assert_eq!(p("5\" pipe,x\n"), [["5\" pipe", "x"]]);
    }

    #[test]
    fn rows_may_differ_in_length() {
        assert_eq!(p("a,b,c\n1\n"), [vec!["a", "b", "c"], vec!["1"]]);
    }

    #[test]
    fn broken_quotes_are_errors() {
        assert!(parse("\"never closed").is_err());
        assert!(parse("\"a\"b,c\n").is_err());
    }
}
