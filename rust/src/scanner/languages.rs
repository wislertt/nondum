use std::ffi::OsStr;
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

#[derive(Debug, Clone)]
pub(super) struct Quote {
    pub mark: String,
    pub escape: bool,
    pub multiline: bool,
    /// A mark written twice inside the string is text.
    pub doubled: bool,
    /// The opener of code inside the string, such as `${`, and its bracket pair.
    pub code: Option<(&'static str, char, char)>,
}

#[derive(Debug, Clone)]
pub struct Language {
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
        extensions: Vec<String>,
        line: Vec<String>,
        block: Vec<(String, String)>,
        mut strings: Vec<String>,
    ) -> Result<Self, String> {
        if extensions.is_empty() {
            return Err("`extensions` names no extension".to_string());
        }
        if let Some(wrong) = extensions
            .iter()
            .find(|own| own.is_empty() || own.contains(['.', '/']))
        {
            return Err(format!(
                "`{wrong}` is not an extension: write what follows the last dot, such as `nix`"
            ));
        }
        if line.is_empty() && block.is_empty() {
            return Err("it needs a `line` or a `block` comment mark".to_string());
        }
        let pairs = block.iter().flat_map(|(open, close)| [open, close]);
        if line
            .iter()
            .chain(pairs)
            .chain(&strings)
            .any(String::is_empty)
        {
            return Err("a mark is empty".to_string());
        }
        strings.sort_by_key(|mark| std::cmp::Reverse(mark.len()));
        let quotes = strings
            .into_iter()
            .map(|mark| Quote {
                escape: true,
                multiline: mark.len() >= 3,
                doubled: false,
                mark,
                code: None,
            })
            .collect();
        Ok(Self {
            extensions,
            file_names: Vec::new(),
            line,
            block,
            quotes,
            dialect: Dialect::Plain,
        })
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

pub fn language_for<'a>(path: &Path, extra: &'a [Language]) -> Option<&'a Language> {
    let file_name = path.file_name()?.to_str()?;
    let extension = path.extension().and_then(OsStr::to_str);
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
    extensions: &[&str],
    line: &[&str],
    block: &[(&str, &str)],
    quotes: &[(&str, Text)],
) -> Language {
    let owned = |marks: &[&str]| marks.iter().map(ToString::to_string).collect();
    let quotes = quotes
        .iter()
        .map(|&(mark, text)| Quote {
            mark: mark.to_string(),
            escape: matches!(text, Escaped | LongEscaped),
            multiline: matches!(text, LongEscaped | LongRaw),
            doubled: dialect == Dialect::Yaml && mark == "'",
            code: match (dialect, mark) {
                (Dialect::JavaScript, "`") | (Dialect::Terraform, "\"") => Some(("${", '{', '}')),
                (Dialect::Shell, "\"") => Some(("$(", '(', ')')),
                _ => None,
            },
        })
        .collect();
    Language {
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
            &["rs"],
            &["//"],
            c_block,
            &[("\"", LongEscaped)],
        ),
        built_in(
            Dialect::Python,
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
            &["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"],
            &["//"],
            c_block,
            &[("\"", Escaped), ("'", Escaped), ("`", LongEscaped)],
        ),
        built_in(
            Dialect::Shell,
            &["sh", "bash", "zsh"],
            &["#"],
            &[],
            &[("\"", LongEscaped), ("'", LongRaw)],
        ),
        built_in(
            Dialect::Yaml,
            &["yaml", "yml"],
            &["#"],
            &[],
            &[("\"", LongEscaped), ("'", LongRaw)],
        ),
        built_in(
            Dialect::Toml,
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
            &["sql"],
            &["--"],
            c_block,
            &[("\"", LongRaw), ("'", LongRaw)],
        ),
        built_in(
            Dialect::Terraform,
            &["tf", "tfvars", "hcl"],
            &["#", "//"],
            c_block,
            &[("\"", Escaped)],
        ),
        built_in(
            Dialect::Dockerfile,
            &["dockerfile"],
            &["#"],
            &[],
            shell_like,
        ),
        built_in(Dialect::Makefile, &["mk"], &["#"], &[], shell_like),
        built_in(Dialect::Html, &["html", "htm"], &[], html_block, &[]),
        built_in(Dialect::Markdown, &["md", "markdown"], &[], html_block, &[]),
    ]
});
