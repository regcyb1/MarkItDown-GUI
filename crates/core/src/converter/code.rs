//! Source code and XML → one fenced code block. The text is kept exactly as
//! written (never reformatted), so output size is bounded by input size.

/// Fenced block for `text`, tagged with the language for `ext`.
pub(crate) fn fence(text: &str, ext: &str) -> String {
    // A fence longer than any backtick run inside, so the content can't close it.
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(longest.max(2) + 1);
    let body = text.trim_end_matches(['\r', '\n']);
    format!("{ticks}{}\n{body}\n{ticks}\n", language(ext))
}

/// Code-fence language tag for a file extension ("" if unknown).
pub(crate) fn language(ext: &str) -> &'static str {
    match ext {
        "py" => "python",
        "rs" => "rust",
        "js" | "mjs" => "javascript",
        "jsx" => "jsx",
        "ts" => "typescript",
        "tsx" => "tsx",
        "go" => "go",
        "java" => "java",
        "kt" => "kotlin",
        "c" | "h" => "c",
        "cpp" | "hpp" | "cc" => "cpp",
        "cs" => "csharp",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "sh" | "bash" | "zsh" => "bash",
        "sql" => "sql",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "ini" => "ini",
        "css" => "css",
        "scss" => "scss",
        "lua" => "lua",
        "r" => "r",
        "scala" => "scala",
        "dart" => "dart",
        "pl" => "perl",
        "ps1" => "powershell",
        "xml" => "xml",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_extension_is_fenced_with_a_language() {
        for ext in crate::CODE_EXTENSIONS {
            assert!(!language(ext).is_empty(), "{ext}");
            assert_eq!(
                fence("x = 1\n", ext),
                format!("```{}\nx = 1\n```\n", language(ext))
            );
        }
    }

    #[test]
    fn content_backticks_cannot_close_the_fence() {
        let md = fence("a ```` b", "md");
        assert!(md.starts_with("`````\n"), "{md}");
        assert!(md.ends_with("\n`````\n"), "{md}");
    }

    #[test]
    fn deeply_nested_xml_stays_input_sized() {
        let xml = format!("{}x{}", "<a>".repeat(1000), "</a>".repeat(1000));
        let md = fence(&xml, "xml");
        assert!(md.len() < xml.len() + 20, "{}", md.len());
    }
}
