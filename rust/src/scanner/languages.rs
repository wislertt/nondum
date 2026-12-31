use std::path::Path;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    Plain,
    Rust,
    Python,
    JavaScript,
    Shell,
    Yaml,
    Toml,
    Sql,
    Terraform,
    Dockerfile,
    Makefile,
    Html,
    Markdown,
}

/// A string that opens and closes with `mark`.
#[derive(Debug, Clone)]
pub(super) struct Quote {
    pub mark: String,
    pub escape: bool,
    pub multiline: bool,
    /// The opener of code inside the string, such as `${`, and its bracket pair.
    pub code: Option<(&'static str, char, char)>,
}

#[derive(Debug, Clone)]
pub struct Language {
    #[cfg_attr(not(test), expect(dead_code))]
    name: String,
    extensions: Vec<String>,
    file_names: Vec<&'static str>,
    pub(super) line: Vec<String>,
    pub(super) block: Vec<(String, String)>,
    /// Longer marks come first.
    pub(super) quotes: Vec<Quote>,
    pub(super) dialect: Dialect,
}

impl Language {
    pub fn new(
        name: String,
        extensions: Vec<String>,
        mut line: Vec<String>,
        mut block: Vec<(String, String)>,
        mut strings: Vec<String>,
    ) -> Self {
        line.retain(|mark| !mark.is_empty());
        block.retain(|(open, close)| !open.is_empty() && !close.is_empty());
        strings.retain(|mark| !mark.is_empty());
        strings.sort_by_key(|mark| std::cmp::Reverse(mark.len()));
        let quotes = strings
            .into_iter()
            .map(|mark| Quote {
                escape: true,
                multiline: mark.len() >= 3,
                mark,
                code: None,
            })
            .collect();
        Self {
            name,
            extensions,
            file_names: Vec::new(),
            line,
            block,
            quotes,
            dialect: Dialect::Plain,
        }
    }

    #[cfg(test)]
    pub fn name(&self) -> &str {
        &self.name
    }

    fn matches(&self, file_name: &str, extension: Option<&str>) -> bool {
        self.file_names.contains(&file_name)
            || extension.is_some_and(|extension| {
                self.extensions
                    .iter()
                    .any(|own| own.eq_ignore_ascii_case(extension))
            })
    }
}

/// `extra` languages win over the built-in ones.
pub fn language_for<'a>(path: &Path, extra: &'a [Language]) -> Option<&'a Language> {
    let file_name = path.file_name()?.to_str()?;
    let extension = path.extension().and_then(|extension| extension.to_str());
    let built_in: &'static [Language] = &BUILT_IN;
    extra
        .iter()
        .chain(built_in)
        .find(|language| language.matches(file_name, extension))
        .or_else(|| {
            let dockerfile = file_name.starts_with("Dockerfile.");
            built_in
                .iter()
                .find(|language| dockerfile && language.dialect == Dialect::Dockerfile)
        })
}

/// A shell or Python script told by its `#!` line, for a file without an extension.
pub fn language_for_script(start: &[u8]) -> Option<&'static Language> {
    let line = start
        .strip_prefix(b"#!")?
        .split(|&byte| byte == b'\n')
        .next()?;
    let line = String::from_utf8_lossy(line);
    let mut words = line.split_whitespace();
    let mut program = words.next()?.rsplit('/').next()?;
    if program == "env" {
        let named = words.find(|word| !word.starts_with('-') && !word.contains('='))?;
        program = named.rsplit('/').next()?;
    }
    let dialect = match program.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.') {
        "sh" | "bash" | "zsh" | "dash" | "ksh" => Dialect::Shell,
        "python" => Dialect::Python,
        _ => return None,
    };
    BUILT_IN.iter().find(|language| language.dialect == dialect)
}

#[derive(Clone, Copy)]
enum Text {
    /// One line, with backslash escapes.
    Escaped,
    /// One line, taken as it is.
    Raw,
    LongEscaped,
    LongRaw,
}

use Text::{Escaped, LongEscaped, LongRaw, Raw};

fn built_in(
    dialect: Dialect,
    name: &str,
    extensions: &[&str],
    line: &[&str],
    block: &[(&str, &str)],
    quotes: &[(&str, Text)],
) -> Language {
    let owned = |marks: &[&str]| marks.iter().map(|mark| mark.to_string()).collect();
    let quotes = quotes
        .iter()
        .map(|&(mark, text)| Quote {
            mark: mark.to_string(),
            escape: matches!(text, Escaped | LongEscaped),
            multiline: matches!(text, LongEscaped | LongRaw),
            code: match (dialect, mark) {
                (Dialect::JavaScript, "`") | (Dialect::Terraform, "\"") => Some(("${", '{', '}')),
                (Dialect::Shell, "\"") => Some(("$(", '(', ')')),
                _ => None,
            },
        })
        .collect();
    Language {
        name: name.to_string(),
        extensions: owned(extensions),
        file_names: match dialect {
            Dialect::Dockerfile => vec!["Dockerfile", "Containerfile"],
            Dialect::Makefile => vec!["Makefile", "makefile", "GNUmakefile"],
            Dialect::Shell => vec![".bashrc", ".bash_profile", ".profile", ".zshrc", ".zshenv"],
            _ => Vec::new(),
        },
        line: owned(line),
        block: block
            .iter()
            .map(|(open, close)| (open.to_string(), close.to_string()))
            .collect(),
        quotes,
        dialect,
    }
}

static BUILT_IN: LazyLock<Vec<Language>> = LazyLock::new(|| {
    let c_block: &[(&str, &str)] = &[("/*", "*/")];
    let html_block: &[(&str, &str)] = &[("<!--", "-->")];
    let shell_like: &[(&str, Text)] = &[("\"", Escaped), ("'", Raw)];
    vec![
        built_in(
            Dialect::Rust,
            "Rust",
            &["rs"],
            &["//"],
            c_block,
            &[("\"", LongEscaped)],
        ),
        built_in(
            Dialect::Python,
            "Python",
            &["py", "pyi"],
            &["#"],
            &[],
            &[
                ("\"\"\"", LongEscaped),
                ("'''", LongEscaped),
                ("\"", Escaped),
                ("'", Escaped),
            ],
        ),
        built_in(
            Dialect::JavaScript,
            "JavaScript and TypeScript",
            &["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"],
            &["//"],
            c_block,
            &[("\"", Escaped), ("'", Escaped), ("`", LongEscaped)],
        ),
        built_in(
            Dialect::Shell,
            "Shell",
            &["sh", "bash", "zsh"],
            &["#"],
            &[],
            &[("\"", LongEscaped), ("'", LongRaw)],
        ),
        built_in(
            Dialect::Yaml,
            "YAML",
            &["yaml", "yml"],
            &["#"],
            &[],
            &[("\"", LongEscaped), ("'", LongRaw)],
        ),
        built_in(
            Dialect::Toml,
            "TOML",
            &["toml"],
            &["#"],
            &[],
            &[
                ("\"\"\"", LongEscaped),
                ("'''", LongRaw),
                ("\"", Escaped),
                ("'", Raw),
            ],
        ),
        built_in(
            Dialect::Sql,
            "SQL",
            &["sql"],
            &["--"],
            c_block,
            &[("\"", LongRaw), ("'", LongRaw)],
        ),
        built_in(
            Dialect::Terraform,
            "Terraform",
            &["tf", "tfvars", "hcl"],
            &["#", "//"],
            c_block,
            &[("\"", Escaped)],
        ),
        built_in(
            Dialect::Dockerfile,
            "Dockerfile",
            &["dockerfile"],
            &["#"],
            &[],
            shell_like,
        ),
        built_in(
            Dialect::Makefile,
            "Makefile",
            &["mk"],
            &["#"],
            &[],
            shell_like,
        ),
        built_in(
            Dialect::Html,
            "HTML",
            &["html", "htm"],
            &[],
            html_block,
            &[],
        ),
        built_in(
            Dialect::Markdown,
            "Markdown",
            &["md", "markdown"],
            &[],
            html_block,
            &[],
        ),
    ]
});
