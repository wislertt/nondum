use std::path::Path;

use rstest::rstest;

use super::*;

fn comments(file: &str, source: &str) -> Vec<Comment> {
    let language = language_for(Path::new(file), &[]).unwrap_or_else(|| panic!("{file}"));
    scan(language, source.as_bytes())
}

/// `line:text` for every comment line that holds the word TODO.
fn todos(file: &str, source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for comment in comments(file, source) {
        for (offset, text) in comment.lines.iter().enumerate() {
            if text.contains("TODO") {
                found.push(format!("{}:{text}", comment.line + offset));
            }
        }
    }
    found
}

#[rstest]
#[case("a.rs", Some("Rust"))]
#[case("a.py", Some("Python"))]
#[case("a.js", Some("JavaScript and TypeScript"))]
#[case("src/a.TSX", Some("JavaScript and TypeScript"))]
#[case("a.sh", Some("Shell"))]
#[case("a.yml", Some("YAML"))]
#[case("a.toml", Some("TOML"))]
#[case("a.sql", Some("SQL"))]
#[case("main.tf", Some("Terraform"))]
#[case("Dockerfile", Some("Dockerfile"))]
#[case("docker/Dockerfile.dev", Some("Dockerfile"))]
#[case("app.dockerfile", Some("Dockerfile"))]
#[case("Makefile", Some("Makefile"))]
#[case("build.mk", Some("Makefile"))]
#[case("a.html", Some("HTML"))]
#[case("README.md", Some("Markdown"))]
#[case("a.txt", None)]
#[case("LICENSE", None)]
fn language_by_file_name(#[case] file: &str, #[case] name: Option<&str>) {
    let language = language_for(Path::new(file), &[]);
    assert_eq!(language.map(Language::name), name);
}

#[rstest]
#[case::line("// TODO: a\nlet x = 1; // TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::doc("/// TODO: a\n//! TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::block("/* TODO: a */\n/**\n * TODO: b\n */", &["1:TODO: a", "3:TODO: b"])]
#[case::nested("/* a /* b */\n TODO: still inside */\nlet s = 1;", &["2:TODO: still inside"])]
#[case::string("let s = \"// TODO: s\";\nlet t = \"a \\\" /* TODO: s */\";", &[])]
#[case::multi_line_string("let s = \"\n// TODO: s\n\";", &[])]
#[case::raw("let s = r#\"a \" // TODO: s\"#; // TODO: a", &["1:TODO: a"])]
#[case::byte_raw("let s = br\"\\\"; // TODO: a", &["1:TODO: a"])]
#[case::quote_char("let c = '\"'; // TODO: a\n// TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::escaped_char("let c = '\\''; let d = b'\\\\'; // TODO: a", &["1:TODO: a"])]
#[case::lifetime("fn f<'a>(x: &'a str) {} // TODO: a", &["1:TODO: a"])]
#[case::identifier_ending_in_r("for_(br#); // TODO: a", &["1:TODO: a"])]
fn rust(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.rs", source), expected);
}

#[rstest]
#[case::line("# TODO: a\ny = 1  # TODO: b\nz = 2#TODO: c", &["1:TODO: a", "2:TODO: b", "3:TODO: c"])]
#[case::string("x = \"# TODO: s\"\ny = '# TODO: s'\nz = f\"{a['b']} # TODO: s\"", &[])]
#[case::triple("\"\"\"\n# TODO: docstring\n\"\"\"\nx = '''\n# TODO: s'''\n# TODO: a", &["6:TODO: a"])]
#[case::no_block("/* TODO: s */", &[])]
fn python(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.py", source), expected);
}

#[rstest]
#[case::line("// TODO: a\nx(); // TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::block("/* TODO: a\n * TODO: b */", &["1:TODO: a", "2:TODO: b"])]
#[case::string("const u = \"http://x // TODO: s\";\nconst v = '/* TODO: s */';", &[])]
#[case::template("const t = `\n// TODO: s\n`;", &[])]
#[case::template_code("const t = `a ${ b({c: '}'}) /* TODO: a */ } // TODO: s`;", &["1:TODO: a"])]
#[case::regex_quote("const r = /[\"']/; // TODO: a\n// TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::regex_backtick("x = s.replace(/`/g, ''); // TODO: a", &["1:TODO: a"])]
#[case::regex_slashes("x = /\\/\\/ TODO: s/;", &[])]
#[case::regex_after_return("return /'/.test(s) // TODO: a", &["1:TODO: a"])]
#[case::division("x = a / 2; y = '/'; // TODO: a", &["1:TODO: a"])]
#[case::division_after_increment("x = a++ / 2; // TODO: a", &["1:TODO: a"])]
#[case::jsx_apostrophe("<p>Don't {/* TODO: a */} can't</p>", &["1:TODO: a"])]
#[case::jsx_closing_tags("<b></b><br /> {x} // TODO: a", &["1:TODO: a"])]
fn javascript(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.ts", source), expected);
}

#[rstest]
#[case::line("# TODO: a\nls # TODO: b\nls;# TODO: c", &["1:TODO: a", "2:TODO: b", "3:TODO: c"])]
#[case::string("echo \"# TODO: s\" '# TODO: s' $'\\' # TODO: s'\necho \"\n# TODO: s\n\"", &[])]
#[case::heredoc("cat <<EOF\n# TODO: s\nEOF\n# TODO: a", &["4:TODO: a"])]
#[case::heredoc_forms("cat <<-'A' <<\"B\" # TODO: a\n# TODO: s\n\tA\n# TODO: s\nB\n# TODO: b", &["1:TODO: a", "6:TODO: b"])]
#[case::not_a_heredoc("x=$((1<<n)) <<<word\n# TODO: a", &["2:TODO: a"])]
#[case::hashes("n=$#; echo ${a#b} ${#c} d#e # TODO: a", &["1:TODO: a"])]
#[case::escaped("echo it\\'s \\# TODO: s\n# TODO: a", &["2:TODO: a"])]
#[case::substitution("x=\"$(f \"# TODO: s\")\"\ny=\"$(\n  g # TODO: a\n)\"", &["3:TODO: a"])]
#[case::unclosed_quote("echo it's\n# TODO: a", &["2:TODO: a"])]
fn shell(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.sh", source), expected);
}

#[rstest]
#[case::line("# TODO: a\nb: 1 # TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::string("a: \"# TODO: s\"\nb: '# TODO: s'\n- \"x # TODO: s\"\nc: [1, \"# TODO: s\"]\nd: {\"e\":\"# TODO: s\"}", &[])]
#[case::multi_line_string("a: \"x\n  # TODO: s\n  y\"", &[])]
#[case::apostrophe("msg: it's here # TODO: a\nb: don't # TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::no_space("url: http://x#TODO", &[])]
#[case::block_scalar("run: |\n  # TODO: a\n  echo \"# TODO: s\"\n  echo it's # TODO: b\nx: '# TODO: s'", &["2:TODO: a", "4:TODO: b"])]
fn yaml(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.yaml", source), expected);
}

#[rstest]
#[case::line("# TODO: a\nb = 1#TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::string("a = \"# TODO: s\"\nb = 'c:\\' # TODO: a", &["2:TODO: a"])]
#[case::triple("a = \"\"\"\n# TODO: s\n\"\"\"\nb = '''\n# TODO: s\n'''", &[])]
fn toml(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.toml", source), expected);
}

#[rstest]
#[case::line("-- TODO: a\nselect 1; -- TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::block("/* TODO: a */", &["1:TODO: a"])]
#[case::string("select '-- TODO: s', 'it''s /* TODO: s */', \"-- TODO: s\";\nselect '\n-- TODO: s';", &[])]
fn sql(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.sql", source), expected);
}

#[rstest]
#[case::line("# TODO: a\n// TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::block("/* TODO: a */", &["1:TODO: a"])]
#[case::string("a = \"# TODO: s\"\nb = \"${f(var.c, \"// TODO: s\")}\"", &[])]
#[case::heredoc("a = <<-EOT\n  # TODO: s\n  EOT\n# TODO: a", &["4:TODO: a"])]
fn terraform(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.tf", source), expected);
}

#[rstest]
#[case::line("# TODO: a\nRUN x # TODO: b", &["1:TODO: a", "2:TODO: b"])]
#[case::string("RUN echo \"# TODO: s\" '# TODO: s'\nLABEL a=it's # TODO: a", &["2:TODO: a"])]
#[case::run_heredoc("RUN <<EOF\n# TODO: a\nEOF", &["2:TODO: a"])]
fn dockerfile(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("Dockerfile", source), expected);
}

#[rstest]
#[case::line("# TODO: a\nall: # TODO: b\n\t# TODO: c", &["1:TODO: a", "2:TODO: b", "3:TODO: c"])]
#[case::string("\t@echo \"# TODO: s\" '# TODO: s'\nX = \\# TODO: s\nY = it's # TODO: a", &["3:TODO: a"])]
fn makefile(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("Makefile", source), expected);
}

#[rstest]
#[case::block("<!-- TODO: a -->\n<p><!--\n  TODO: b\n--></p>", &["1:TODO: a", "3:TODO: b"])]
#[case::text("<p>TODO: text, it's // here</p>", &[])]
#[case::string("<a title=\"<!-- TODO: s -->\" alt='<!-- TODO: s -->'>x</a>", &[])]
#[case::apostrophe("<p>it's <!-- TODO: a --> isn't</p>", &["1:TODO: a"])]
fn html(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.html", source), expected);
}

#[rstest]
#[case::block("<!-- TODO: a -->\ntext <!-- TODO: b --> text\n<!--\nTODO: c\n-->", &["1:TODO: a", "2:TODO: b", "4:TODO: c"])]
#[case::text("TODO: text\n\"<!-- TODO: a -->\"", &["2:TODO: a"])]
#[case::fence("```md\n<!-- TODO: s -->\n```\n~~~~\n~~~\n<!-- TODO: s -->\n~~~~\n<!-- TODO: a -->", &["8:TODO: a"])]
#[case::fence_in_list("- ```\n  <!-- TODO: s -->\n  ```\n> ```\n> <!-- TODO: s -->\n> ```", &[])]
#[case::fence_deep_in_list("1. a\n\n    ```\n    <!-- TODO: s -->\n    ```", &[])]
#[case::fence_unclosed("```\n<!-- TODO: s -->", &[])]
#[case::fence_ends_with_quote("> ```\n> x\n\n<!-- TODO: a -->", &["4:TODO: a"])]
#[case::lone_indented_backticks("    ```\n\n<!-- TODO: a -->", &["3:TODO: a"])]
#[case::indented("- item\n\n    <!-- TODO: a -->", &["3:TODO: a"])]
#[case::inline_code("`<!-- TODO: s -->` and ``a ` <!-- TODO: s -->``\n`two\nlines <!-- TODO: s -->`", &[])]
#[case::lone_backtick("a ` b\n\n<!-- TODO: a --> `", &["3:TODO: a"])]
#[case::backticks_in_two_items("- a ` b\n- <!-- TODO: a --> ` c", &["2:TODO: a"])]
#[case::escaped_backtick("\\` <!-- TODO: a --> `", &["1:TODO: a"])]
#[case::lone_opener("write <!-- to open\n\n```\n<!-- TODO: s -->\n```", &[])]
fn markdown(#[case] source: &str, #[case] expected: &[&str]) {
    assert_eq!(todos("a.md", source), expected);
}

fn placed(file: &str, source: &str) -> Vec<(usize, usize, bool, bool, Vec<String>)> {
    comments(file, source)
        .into_iter()
        .map(|c| (c.line, c.indent, c.code_before, c.code_after, c.lines))
        .collect()
}

fn text(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

#[test]
fn comments_carry_their_place() {
    let source = "  // a\nx(); // b\n/* c */ y();\n  /*\n   * d\n   */";
    assert_eq!(
        placed("a.rs", source),
        [
            (1, 2, false, false, text(&["a"])),
            (2, 5, true, false, text(&["b"])),
            (3, 0, false, true, text(&["c"])),
            (4, 2, false, false, text(&["", "d", ""])),
        ]
    );
}

#[test]
fn crlf_ends_and_a_byte_order_mark_change_nothing() {
    assert_eq!(
        placed("a.sh", "\u{feff}# a\r\ncat <<E\r\n# s\r\nE\r\n# b\r\n"),
        [
            (1, 0, false, false, text(&["a"])),
            (5, 0, false, false, text(&["b"])),
        ]
    );
}

#[test]
fn text_that_is_not_utf8_is_still_read() {
    let language = language_for(Path::new("a.py"), &[]).unwrap();
    let found = scan(language, b"x = '\xff'\n# TODO: caf\xe9\n");
    assert_eq!(found[0].lines, ["TODO: caf\u{fffd}"]);
    assert_eq!(found[0].line, 2);
}

#[rstest]
#[case("a.rs")]
#[case("a.py")]
#[case("a.ts")]
#[case("a.sh")]
#[case("a.yaml")]
#[case("a.toml")]
#[case("a.sql")]
#[case("a.tf")]
#[case("Dockerfile")]
#[case("Makefile")]
#[case("a.html")]
#[case("a.md")]
fn odd_input_does_not_crash(#[case] file: &str) {
    let pieces = [
        "", "\"", "'", "`", "/", "/*", "*/", "<!--", "-->", "#", "--", "<<", "<<E", "${", "$(",
        "r#", "\\", "<a ", "```", ">", "|", "\r", "\n", "é", "=", ": ",
    ];
    for a in pieces {
        for b in pieces {
            for c in pieces {
                comments(file, &format!("{a}{b}{c}"));
                comments(file, &format!("{a}\n{b} {c}"));
            }
        }
    }
    comments(file, &"${`".repeat(20_000));
    comments(file, &"\"$(".repeat(20_000));
}

#[test]
fn an_extra_language_comes_before_the_built_in_ones() {
    let owned = |marks: &[&str]| marks.iter().map(|m| m.to_string()).collect::<Vec<_>>();
    let pair = |open: &str, close: &str| (open.to_string(), close.to_string());
    let nix = Language::new(
        "nix".to_string(),
        owned(&["nix", "md"]),
        owned(&["#", ""]),
        vec![pair("/*", "*/"), pair("", "")],
        owned(&["\"", ""]),
    );
    let extra = [nix];
    let language = language_for(Path::new("a.nix"), &extra).unwrap();
    let found = scan(language, b"a = \"# s\"; # a\n/* b */");
    let lines: Vec<_> = found.iter().flat_map(|c| &c.lines).collect();
    assert_eq!(lines, ["a", "b"]);
    assert_eq!(
        language_for(Path::new("a.md"), &extra).unwrap().name(),
        "nix"
    );
}
