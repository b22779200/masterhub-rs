//! One text from a program and its arguments, by the rules that Windows programs use to take
//! it apart again (`CommandLineToArgvW` and the C runtime).

/// The program is always in quotes. Without them `C:\My Tools\hub.exe` would start
/// `C:\My.exe` if somebody put one there.
pub(crate) fn join(program: &str, args: &[String]) -> String {
    let mut line = format!("\"{program}\"");
    for arg in args {
        line.push(' ');
        push_quoted(&mut line, arg);
    }
    line
}

fn push_quoted(line: &mut String, arg: &str) {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        line.push_str(arg);
        return;
    }
    line.push('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                // Backslashes count double in front of a quote, and one more hides it.
                line.extend(std::iter::repeat_n('\\', backslashes + 1));
                backslashes = 0;
            }
            _ => backslashes = 0,
        }
        line.push(c);
    }
    line.extend(std::iter::repeat_n('\\', backslashes));
    line.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Follows the published rules, apart from two quotes in a row, which `join` never makes
    /// inside an argument.
    #[cfg(not(windows))]
    fn split(line: &str) -> Vec<String> {
        let (program, rest) = line.strip_prefix('"').unwrap().split_once('"').unwrap();
        let mut args = vec![program.to_string()];
        let mut current: Option<String> = None;
        let (mut quoted, mut backslashes) = (false, 0);
        for c in rest.chars() {
            if c == '\\' {
                backslashes += 1;
                continue;
            }
            if c == '"' {
                let text = current.get_or_insert_default();
                text.extend(std::iter::repeat_n('\\', backslashes / 2));
                if backslashes % 2 == 1 {
                    text.push('"');
                } else {
                    quoted = !quoted;
                }
                backslashes = 0;
                continue;
            }
            if backslashes > 0 {
                let text = current.get_or_insert_default();
                text.extend(std::iter::repeat_n('\\', backslashes));
                backslashes = 0;
            }
            if matches!(c, ' ' | '\t') && !quoted {
                args.extend(current.take());
            } else {
                current.get_or_insert_default().push(c);
            }
        }
        if backslashes > 0 {
            let text = current.get_or_insert_default();
            text.extend(std::iter::repeat_n('\\', backslashes));
        }
        args.extend(current);
        args
    }

    /// Asks Windows itself.
    #[cfg(windows)]
    fn split(line: &str) -> Vec<String> {
        use windows::core::HSTRING;
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::UI::Shell::CommandLineToArgvW;
        let mut count = 0;
        // SAFETY: Windows returns `count` null-terminated texts in one block, which is freed
        // after they are copied.
        unsafe {
            let list = CommandLineToArgvW(&HSTRING::from(line), &mut count);
            assert!(!list.is_null());
            let args = std::slice::from_raw_parts(list, count as usize)
                .iter()
                .map(|arg| arg.to_string().unwrap())
                .collect();
            LocalFree(Some(HLOCAL(list.cast())));
            args
        }
    }

    #[test]
    fn every_argument_comes_back_as_it_was() {
        let program = "C:\\Program Files\\中文 資料夾\\hub.exe";
        let tricky = [
            "--serve",
            "",
            " ",
            "a b",
            "tab\there",
            "\"",
            "a\"b",
            "\\",
            "\\\\",
            "a\\",
            "a b\\",
            "a b\\\\",
            "\\\"",
            "a\\\"b c",
            "\\\\\"",
            "C:\\x\\",
            "C:\\My Files\\",
            "/c",
            "&calc",
            "a & b",
            "設定 檔.json",
            "'x y'",
            "^",
            "|",
            "a\\b c\\d",
        ];
        for first in tricky {
            for second in tricky {
                let args = [first.to_string(), second.to_string()];
                let line = join(program, &args);
                assert_eq!(split(&line), [program, first, second], "{line}");
            }
        }
    }

    #[test]
    fn plain_arguments_stay_readable() {
        let args = ["--mode", "native"].map(String::from);
        assert_eq!(join("C:\\a.exe", &args), "\"C:\\a.exe\" --mode native");
    }
}
